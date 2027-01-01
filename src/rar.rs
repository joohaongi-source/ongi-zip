//! RAR 풀기. 해제 엔진은 UnRAR(Alexander L. Roshal)의 공개 소스를 고치지 않고 씁니다.
//! UnRAR가 직접 파일을 만들게 하지 않고 내용만 받아, 경로 검사와 저장은 다른 형식과 똑같이 engine.rs가 맡습니다.
use crate::engine::{Item,Job,checkpoint,clean};
use anyhow::{Context,Result,anyhow,bail,ensure};
use std::{io::{self,Read},os::windows::ffi::OsStrExt,path::Path,sync::{Mutex,mpsc::{Receiver,SyncSender,sync_channel}}};
use unrar_sys as un;
use zip::result::ZipError;

/// UnRAR는 오류 상태를 전역 변수에 두므로 한 번에 하나만 엽니다.
static ONE:Mutex<()>=Mutex::new(());
const LARGE_DICT:i32=25;
/// UnRAR의 RARHeaderDataEx. 원본은 빈칸 없이 붙은 구조(pack 1)인데 unrar_sys의 정의는 그렇지 않아,
/// 64비트에서 comment 뒤의 값(링크 종류 등)이 어긋난다. 그래서 여기서 바로 정의한다.
#[repr(C,packed)]
struct Head{archive:[u8;1024],archive_w:[u16;1024],name:[u8;1024],name_w:[u16;1024],flags:u32,packed:[u32;2],size:[u32;2],host:u32,crc:u32,time:u32,version:u32,method:u32,attr:u32,
 comment:usize,comment_info:[u32;3],dict:u32,hash_type:u32,hash:[u8;32],link:u32,rest:[u8;4096]}
enum Msg{Start(Item),Data(Vec<u8>),End(i32)}
/// UnRAR가 부르는 함수에 넘기는 값. 나눠진 파일의 다음 조각이 없으면 missing에 이름을 남깁니다.
struct Link<'a>{pw:Vec<u16>,tx:Option<&'a SyncSender<Result<Msg>>>,missing:Option<String>}

extern "C" fn answer(what:u32,user:isize,a:isize,b:isize)->i32{
 // SAFETY: user는 열려 있는 동안 살아 있는 Link이고, 나머지 포인터는 UnRAR가 이 호출 동안만 빌려 줍니다.
 let link=unsafe{&mut *(user as *mut Link)};
 match what{
  un::UCM_PROCESSDATA=>{let v=unsafe{std::slice::from_raw_parts(a as *const u8,b as usize)}.to_vec();
   if link.tx.is_some_and(|t|t.send(Ok(Msg::Data(v))).is_ok()){1}else{-1}}
  un::UCM_NEEDPASSWORDW=>{if link.pw.is_empty()||link.pw.len()>=b as usize{return -1}
   unsafe{std::ptr::copy_nonoverlapping(link.pw.as_ptr(),a as *mut u16,link.pw.len());*(a as *mut u16).add(link.pw.len())=0;}1}
  un::UCM_CHANGEVOLUMEW if b==un::RAR_VOL_ASK=>{
   let p=a as *const u16;let n=(0..32768).take_while(|&i|unsafe{*p.add(i)}!=0).count();
   let name=String::from_utf16_lossy(unsafe{std::slice::from_raw_parts(p,n)});
   link.missing=Some(name.rsplit(['\\','/']).next().unwrap_or_default().into());-1}
  un::UCM_CHANGEVOLUMEW=>1,
  _=>0,
 }
}
fn failed(code:i32,link:&Link)->Option<anyhow::Error>{
 if let Some(n)=&link.missing{return Some(anyhow!("나눠진 RAR의 다음 조각이 없습니다: {n}"))}
 Some(match code{
  un::ERAR_SUCCESS=>return None,
  un::ERAR_MISSING_PASSWORD=>ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED).into(),
  un::ERAR_BAD_PASSWORD=>ZipError::InvalidPassword.into(),
  un::ERAR_BAD_DATA|un::ERAR_BAD_ARCHIVE=>io::Error::new(io::ErrorKind::InvalidData,"RAR checksum 오류").into(),
  un::ERAR_EOPEN|un::ERAR_EREAD=>anyhow!("RAR 파일을 읽을 수 없습니다"),
  un::ERAR_NO_MEMORY|LARGE_DICT=>anyhow!("RAR를 풀 메모리가 모자랍니다"),
  _=>anyhow!("지원하지 않는 RAR 구조입니다 (코드 {code})"),
 })
}
struct Open(*const un::Handle);
impl Drop for Open{fn drop(&mut self){if !self.0.is_null(){unsafe{un::RARCloseArchive(self.0);}}}}
fn seen(h:&Head)->Result<Item>{
 let (flags,time,packed,size,hash,crc,method,link,name)=(h.flags,h.time,h.packed,h.size,h.hash_type,h.crc,h.method,h.link,h.name_w);
 // 1~3은 바로가기, 4는 하드 링크, 5는 다른 항목을 가리키는 사본입니다.
 ensure!(link==0,"보호를 위해 RAR 안의 링크 항목을 차단했습니다");
 let n=name.iter().position(|c|*c==0).context("파일명이 너무 깁니다")?;ensure!(n<name.len()-1,"파일명이 너무 깁니다");
 let dir=flags&un::RHDF_DIRECTORY!=0;let wide=|v:[u32;2]|u64::from(v[1])<<32|u64::from(v[0]);let t=time;
 Ok(Item{name:clean(&String::from_utf16(&name[..n]).context("파일명 인코딩 오류")?)?,dir,
  size:if dir{0}else{wide(size)},packed:(!dir).then(||wide(packed)),
  method:if method==0x30{"Store".into()}else{"RAR".into()},
  date:if t>>16==0{String::new()}else{format!("{:04}-{:02}-{:02} {:02}:{:02}",(t>>25)+1980,t>>21&15,t>>16&31,t>>11&31,t>>5&63)},
  // 여러 조각에 걸친 파일은 첫 조각의 값이라 전체 내용과 다르므로 보여 주지 않습니다.
  crc:if hash==un::RAR_HASH_CRC32&&!dir&&flags&un::RHDF_SPLITAFTER==0{format!("{:08X}",crc)}else{String::new()},
  attr:if flags&un::RHDF_ENCRYPTED!=0{"암호화".into()}else{String::new()},..Default::default()})
}
/// 항목마다 each를 부릅니다. list면 내용 없이 목록만 읽습니다.
fn run(path:&Path,pw:&str,j:&Job,list:bool,tx:Option<&SyncSender<Result<Msg>>>,mut each:impl FnMut(Item)->Result<i32>)->Result<()>{
 let _one=ONE.lock().unwrap_or_else(|e|e.into_inner());
 let name:Vec<u16>=path.as_os_str().encode_wide().chain(Some(0)).collect();
 let mut link=Link{pw:pw.encode_utf16().collect(),tx,missing:None};let user=&mut link as *mut Link;
 let mut a=un::OpenArchiveDataEx::new(name.as_ptr(),if list{un::RAR_OM_LIST}else{un::RAR_OM_EXTRACT});
 a.callback=Some(answer);a.user_data=user as isize;
 // SAFETY: a와 link는 Open이 닫힐 때까지 살아 있고, 이 스레드만 씁니다.
 let check=|code:i32|match failed(code,unsafe{&*user}){Some(e)=>Err(e),None=>Ok(())};
 let h=Open(unsafe{un::RAROpenArchiveEx(&mut a as *mut _ as *const _)});
 check(a.open_result as i32)?;ensure!(!h.0.is_null(),"RAR 파일을 읽을 수 없습니다");
 ensure!(a.flags&un::ROADF_VOLUME==0||a.flags&un::ROADF_FIRSTVOLUME!=0,"나눠진 RAR의 첫 번째 조각(part1 또는 .rar)을 여세요");
 let mut count=0;
 loop{checkpoint(j)?;
  // SAFETY: 숫자만 있는 구조라 0으로 채워도 됩니다.
  let mut d:Box<Head>=Box::new(unsafe{std::mem::zeroed()});
  let code=unsafe{un::RARReadHeaderEx(h.0,&mut *d as *mut Head as *const _)};
  if code==un::ERAR_END_ARCHIVE{break}check(code)?;count+=1;
  let what=each(seen(&d)?)?;
  let code=unsafe{un::RARProcessFileW(h.0,what,std::ptr::null(),std::ptr::null())};checkpoint(j)?;
  if what==un::RAR_TEST{let r=check(code);if let (Some(t),Ok(()))=(tx,&r){let _=t.send(Ok(Msg::End(code)));}r?}else{check(code)?}
 }
 // 옛 RAR는 파일명까지 잠근 암호가 틀려도 오류 대신 빈 목록을 줄 때가 있습니다.
 if count==0&&a.flags&un::ROADF_ENCHEADERS!=0{return Err(ZipError::InvalidPassword.into())}
 Ok(())
}
pub fn list(path:&Path,pw:&str,j:&Job,mut push:impl FnMut(Item)->Result<()>)->Result<()>{
 run(path,pw,j,true,None,|it|{push(it)?;Ok(un::RAR_SKIP)})
}
/// 암호가 걸린 항목이나 목록이 있는지.
pub fn locked(path:&Path)->bool{
 let mut found=false;let r=list(path,"",&crate::engine::job(),|it|{found|=it.attr=="암호화";Ok(())});
 found||r.is_err_and(|e|matches!(e.downcast_ref::<ZipError>(),Some(ZipError::UnsupportedArchive(t)) if *t==ZipError::PASSWORD_REQUIRED))
}
/// 밀어 주는 방식의 UnRAR를 다른 형식처럼 읽을 수 있게 합니다.
struct Pull<'a>{rx:&'a Receiver<Result<Msg>>,now:Vec<u8>,at:usize,end:bool,error:Option<anyhow::Error>}
impl Read for Pull<'_>{fn read(&mut self,b:&mut[u8])->io::Result<usize>{
 while self.at==self.now.len()&&!self.end{match self.rx.recv(){
  Ok(Ok(Msg::Data(v)))=>{self.now=v;self.at=0;}
  Ok(Ok(Msg::End(_)))=>self.end=true,
  Ok(Err(e))=>{self.end=true;let t=format!("{e:#}");self.error=Some(e);return Err(io::Error::other(t))}
  _=>{self.end=true;return Err(io::ErrorKind::UnexpectedEof.into())}}}
 let n=b.len().min(self.now.len()-self.at);b[..n].copy_from_slice(&self.now[self.at..self.at+n]);self.at+=n;Ok(n)
}}
/// 순서대로 항목을 넘깁니다. want가 고르지 않은 항목은 빈 내용으로 부릅니다.
pub fn walk(path:&Path,pw:&str,j:&Job,want:impl Fn(usize)->bool+Send,mut action:impl FnMut(usize,Item,&mut dyn Read)->Result<()>)->Result<()>{
 let (tx,rx)=sync_channel::<Result<Msg>>(4);
 std::thread::scope(|scope|{
  let rx=rx;
  scope.spawn(move||{let mut i=0;
   let r=run(path,pw,j,false,Some(&tx),|it|{let on=want(i)&&!it.dir;i+=1;
    // 받는 쪽이 멈췄으면 여기서도 멈춥니다.
    tx.send(Ok(Msg::Start(it))).map_err(|_|anyhow!("작업이 중단되었습니다"))?;if !on{let _=tx.send(Ok(Msg::End(0)));}Ok(if on{un::RAR_TEST}else{un::RAR_SKIP})});
   if let Err(e)=r{let _=tx.send(Err(e));}});
  let mut i=0;
  loop{match rx.recv(){
   Err(_)=>return Ok(()),Ok(Err(e))=>return Err(e),
   Ok(Ok(Msg::Start(it)))=>{let mut p=Pull{rx:&rx,now:vec![],at:0,end:false,error:None};
    let r=action(i,it,&mut p);i+=1;
    // 읽는 도중의 오류는 암호 문제인지 가릴 수 있게 원래 모양으로 돌려줍니다.
    if let Some(e)=p.error.take(){return Err(e)}r?;
    let left=io::copy(&mut p,&mut io::sink());if let Some(e)=p.error.take(){return Err(e)}ensure!(left?==0,"원본 크기 불일치");}
   Ok(Ok(_))=>bail!("RAR 처리 순서 오류"),
  }}
 })
}

#[cfg(test)]
mod tests{
 use crate::{engine::*,password::{self,Ask,Kind}};use std::{collections::BTreeSet,path::{Path,PathBuf}};
 fn sample(n:&str)->PathBuf{Path::new(env!("CARGO_MANIFEST_DIR")).join("src/testdata/rar").join(n)}
 fn open(n:&str,pw:&str)->anyhow::Result<List>{scan(&sample(n),&Settings::default(),pw,&job())}
 fn unpack(n:&str,pw:&str,sel:&[&str])->anyhow::Result<(tempfile::TempDir,List)>{
  let t=tempfile::tempdir()?;let s=Settings::default();let l=open(n,pw)?;
  let sel:BTreeSet<String>=sel.iter().map(|x|x.to_string()).collect();
  extract(&l,t.path(),&sel,&s,pw,&job()).inspect_err(|_|assert_eq!(std::fs::read_dir(t.path()).unwrap().count(),0,"실패한 풀기가 파일을 남김"))?;Ok((t,l))
 }
 fn crc(p:&Path)->String{format!("{:08X}",crc32fast::hash(&std::fs::read(p).unwrap()))}
 fn kind_of(n:&str,pw:&str)->Option<Kind>{unpack(n,pw,&[]).err().and_then(|e|password::mark(e,&sample(n),pw).downcast_ref::<Ask>().map(|a|a.kind))}
 #[test]#[allow(non_snake_case)]
 fn RAR를_풀면_내용이_같다(){
  for (n,pw) in [("rar5-crc.rar",""),("rar5-solid.rar",""),("rar3-solid.rar",""),("rar5-subdirs.rar",""),("unicode.rar",""),("rar5-vols.part1.rar",""),("rar5-psw.rar","password"),("rar5-hpsw.rar","password"),("rar3-comment-hpsw.rar","password"),("rar3-comment-psw.rar","password")]{
   let (t,l)=unpack(n,pw,&[]).unwrap_or_else(|e|panic!("{n} {e:#}"));assert!(l.items.iter().any(|x|!x.dir),"{n}");
   for it in l.items.iter().filter(|x|!x.dir){let p=t.path().join(&it.name);assert_eq!(p.metadata().unwrap().len(),it.size,"{n} {}",it.name);if it.size>0&&!it.crc.is_empty()&&it.attr.is_empty(){assert_eq!(crc(&p),it.crc,"{n} {}",it.name);}}
   verify(&l,&Settings::default(),pw,&job()).unwrap();
  }
  assert_eq!(crc(&unpack("rar5-hpsw.rar","password",&[]).unwrap().0.path().join("stest2.txt")),"C5B7E6A2");
 }
 #[test]#[allow(non_snake_case)]
 fn 고른_항목만_푼다(){
  for n in ["rar5-solid.rar","rar3-solid.rar","rar5-crc.rar"]{let (t,_)=unpack(n,"",&["stest2.txt"]).unwrap();
   assert!(!t.path().join("stest1.txt").exists());assert_eq!(crc(&t.path().join("stest2.txt")),"C5B7E6A2","{n}");}
 }
 #[test]#[allow(non_snake_case)]
 fn 암호가_없거나_틀리면_다시_묻는다(){
  for n in ["rar5-psw.rar","rar5-hpsw.rar","rar3-comment-hpsw.rar"]{
   assert_eq!(kind_of(n,""),Some(Kind::Needed),"{n}");assert!(matches!(kind_of(n,"wrong"),Some(Kind::Wrong|Kind::Unsure)),"{n} {:?}",unpack(n,"wrong",&[]).err());assert_eq!(kind_of(n,"password"),None,"{n}");}
 }
 #[test]#[allow(non_snake_case)]
 fn 조각이_빠지면_이유를_알린다(){
  let t=tempfile::tempdir().unwrap();let p=t.path().join("rar5-vols.part1.rar");std::fs::copy(sample("rar5-vols.part1.rar"),&p).unwrap();
  let s=Settings::default();let e=scan(&p,&s,"",&job()).and_then(|l|extract(&l,t.path(),&Default::default(),&s,"",&job())).unwrap_err();
  let m=crate::flow::explain(&e);assert!(m.contains("part2")&&m.contains("같은 폴더"),"{m}");
  let m=crate::flow::explain(&open("rar5-vols.part2.rar","").err().unwrap());assert!(m.contains("첫 번째 조각"),"{m}");
  assert_eq!(stem(Path::new("사진.part1.rar")),"사진");assert_eq!(stem(Path::new("사진.part01.rar")),"사진");assert_eq!(stem(Path::new("a.party.rar")),"a.party");
 }
 #[test]#[allow(non_snake_case)]
 fn 링크와_손상된_RAR는_막는다(){
  for n in ["rar5-symlink-unix.rar","rar5-hlink.rar","rar5-dups.rar"]{let r=open(n,"");assert!(r.is_err(),"{n} {:?}",r.unwrap().items);assert!(format!("{:#}",open(n,"").err().unwrap()).contains("링크"),"{n}");}
  let t=tempfile::tempdir().unwrap();let p=t.path().join("bad.rar");let s=Settings::default();
  let mut b=std::fs::read(sample("rar3-solid.rar")).unwrap();for x in &mut b[80..100]{*x^=0x5a}std::fs::write(&p,b).unwrap();
  let e=scan(&p,&s,"",&job()).and_then(|l|verify(&l,&s,"",&job())).unwrap_err();
  assert!(crate::flow::explain(&e).contains("손상"),"{e:#}");assert!(password::mark(e,&p,"x").downcast_ref::<Ask>().is_none());
  std::fs::write(&p,b"this is not a rar").unwrap();assert!(crate::flow::explain(&scan(&p,&s,"",&job()).err().unwrap()).contains("손상"));
 }
 #[test]#[allow(non_snake_case)]
 fn 중간에_취소하면_멈춘다(){
  let l=open("rar5-vols.part1.rar","").unwrap();let j=job();
  let e=visit(&l,&Settings::default(),"",&Default::default(),&j,|_,r|{let mut b=[0;10];r.read_exact(&mut b)?;j.lock().unwrap().cancel=true;std::io::copy(r,&mut std::io::sink())?;Ok(())}).unwrap_err();
  assert!(crate::flow::cancelled(&e),"{e:#}");
 }
}
