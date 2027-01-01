use anyhow::{anyhow,bail,ensure,Context,Result};
use std::{collections::{BTreeMap,BTreeSet,HashSet}, fs::{self,File}, io::{self,Read,Write,Seek,BufReader,BufWriter}, path::{Path,PathBuf},sync::{Arc,Mutex,Condvar,atomic::{AtomicBool,AtomicUsize,Ordering::SeqCst}},time::{Instant,Duration}};
use sha2::{Digest,Sha256};
use tempfile::NamedTempFile;
use serde::{Serialize,Deserialize};
use sevenz_rust2 as sz;
use lzma_rust2::{XzReader,XzWriter,XzOptions};

pub const FORMATS:&[&str]=&["zip","7z","tar","tar.gz","tar.xz","gz","bz2","xz","zst"];
pub const LEVELS:&[&str]=&["압축하지 않음","가장 빠르게","자동 최적화","일반 압축","높은 압축","최고 압축","초고압축","사용자 지정"];
pub const PURPOSE:&[&str]=&["균형","최대한 작게","최대한 빠르게","다른 사람과 공유","장기 보관","저사양 PC"];
pub const COLS:&[&str]=&["이름","원본 크기","압축 크기","절감률","종류","수정 날짜","경로","압축 방식","속성","CRC","설명"];
pub const RISK:&str="exe com scr cmd bat msi vbs js ps1 lnk url hta dll reg pif cpl iso jar wsf chm";
pub const OPEN:&[&str]=&["zip","alz","egg","cab","zipx","jar","apk","7z","tar","tgz","tbz","tbz2","txz","gz","bz2","xz","zst","zstd","rar","iso","001"];
#[derive(Clone,Serialize,Deserialize)]
#[serde(default)]
pub struct Settings {
 pub alg:usize,pub dict:usize,pub block:usize,pub toolbar_items:[bool;10],pub tree:bool,pub right:bool,pub status:bool,pub toolbar:bool,pub comment:bool,pub cols:[bool;11],pub theme:usize,pub font:f32,pub level:usize,pub custom:i64,pub format:usize,pub purpose:usize,pub verify_mb:u64,pub verify:bool,pub open:bool,pub dest:String,pub collision:usize,pub limit:u64,pub exclude:String,pub warn:String,pub encoding:usize,pub recent:Vec<PathBuf>,pub remember:bool,pub flat:bool,pub close_pack:bool,pub close_unpack:bool,pub smart:bool,pub threads:usize,pub solid:bool,pub split:u64,pub top:bool,pub ram:usize,pub shell:bool,pub quick_zip:bool,pub ext:Vec<String>,pub context:[bool;8],pub auto:bool,
 /// 완료 창 자동 닫기를 기본으로 바꾼 설정 판. 예전 파일에는 없어 0으로 읽힌다.
 #[serde(default)]pub flow:u32,
 /// 압축이 끝나면 폴더 열기. 풀기는 open을 쓴다.
 pub open_pack:bool,
}
impl Default for Settings {fn default()->Self{ Self{alg:0,dict:16,block:32,toolbar_items:[true;10],tree:true,right:false,status:true,toolbar:true,comment:false,cols:[true,true,true,true,true,true,false,false,false,false,false],theme:6,font:14.,level:3,custom:7,format:0,purpose:0,verify_mb:0,verify:true,open:false,dest:String::new(),collision:0,limit:32,exclude:String::new(),warn:RISK.into(),encoding:0,recent:vec![],remember:false,flat:false,close_pack:true,close_unpack:true,smart:true,threads:1,solid:true,split:0,top:false,ram:256,shell:false,quick_zip:true,ext:vec![],context:[true;8],auto:false,flow:2,open_pack:false}}}
#[cfg(test)]
// 시험이 실제 사용자의 설정이나 동시에 도는 다른 시험의 설정을 바꾸지 않게 한다.
pub fn settings_file()->PathBuf{std::env::temp_dir().join(format!("ongi-zip-test-{}-{:?}",std::process::id(),std::thread::current().id())).join("settings.json")}
#[cfg(not(test))]
pub fn settings_file()->PathBuf{std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("ONGI ZIP").join("settings.json")}
impl Settings{
 pub fn load()->Self{Self::load_at(&settings_file())}
 pub(crate) fn load_at(path:&Path)->Self{let mut s:Self=fs::read(path).ok().and_then(|v|serde_json::from_slice(&v).ok()).unwrap_or_default();
 if s.flow==0{s.close_pack=true;s.close_unpack=true;s.flow=1;}
 // 새 디자인이 나오기 전의 기본값을 그대로 쓰던 것만 새 기본값으로 바꾼다. 직접 고른 테마와 글자 크기는 둔다.
 if s.flow==1{if s.theme==1{s.theme=6}if s.font==13.{s.font=14.}s.right=false;s.flow=2;}
 s.format=s.format.min(8);s.level=s.level.min(7);s.custom=s.custom.clamp(1,9);s.font=s.font.clamp(12.,20.);s.purpose=s.purpose.min(5);s.limit=s.limit.clamp(1,65536);s.threads=s.threads.clamp(1,16);s.ram=s.ram.clamp(64,2048);s.split=s.split.min(65536);s.cols[0]=true;
 s.encoding=s.encoding.min(4);if s.theme>=crate::appearance::NAMES.len(){s.theme=0;}s.collision=s.collision.min(2);s.alg=s.alg.min(2);
 s.block=s.block.clamp(1,1024);s.dict=s.dict.clamp(1,64);s.verify_mb=s.verify_mb.min(65536);s}
 pub fn save(&self)->Result<()>{self.save_at(&settings_file())}
 pub(crate) fn save_at(&self,p:&Path)->Result<()>{fs::create_dir_all(parent(&p))?;let mut t=NamedTempFile::new_in(parent(&p))?;serde_json::to_writer_pretty(&mut t,self)?;t.persist(p)?;Ok(())}
 pub fn strength(&self)->i64{[0,1,3,5,7,9,12,self.custom][self.level]}
}
#[derive(Clone,Default,Debug)]
pub struct Item{pub name:String,pub dir:bool,pub size:u64,pub packed:Option<u64>,pub method:String,pub date:String,pub crc:String,pub attr:String,pub note:String}
#[derive(Default)]
pub struct List{pub path:PathBuf,pub items:Vec<Item>,pub comment:String,pub packed:u64,pub total:u64}
#[derive(Default)]
pub struct Progress{pub title:String,pub file:String,pub n:usize,pub count:usize,pub done:u64,pub total:u64,pub current:u64,pub size:u64,pub output:u64,pub pause:bool,pub cancel:bool,pub detail:String}
pub type Job=Arc<Mutex<Progress>>;
pub fn job()->Job{Default::default()}
pub(crate) fn checkpoint(j:&Job)->io::Result<()> {loop{let p=j.lock().unwrap();if p.cancel{return Err(io::Error::other("작업이 취소되었습니다."))}if !p.pause{return Ok(())}drop(p);std::thread::sleep(Duration::from_millis(60));}}
impl Progress{
 /// 전체 진행 비율. 크기로 잴 수 없는 마무리 단계는 개수로 잽니다.
 pub fn part(&self)->Option<f32>{let (a,b)=if self.total>0{(self.done,self.total)}else{(self.n as u64,self.count as u64)};(b>0).then(||(a as f32/b as f32).min(1.))}
}
pub fn stage(j:&Job,t:&str,total:u64,n:usize){let mut p=j.lock().unwrap();p.title=t.into();p.total=total;p.count=n;p.n=0;p.done=0;p.current=0;p.output=0;p.file.clear();}
fn begin(j:&Job,name:&str,size:u64){let mut p=j.lock().unwrap();p.file=name.into();p.current=0;p.size=size;}
fn advance(j:&Job,n:usize){let mut p=j.lock().unwrap();p.current+=n as u64;p.done+=n as u64;}
struct Meter<'a,R>(R,&'a Job);
impl<R:Read> Read for Meter<'_,R>{fn read(&mut self,b:&mut[u8])->io::Result<usize>{checkpoint(self.1)?;let n=self.0.read(b)?;advance(self.1,n);Ok(n)}}
struct Count<'a,W>(W,&'a Job,u64);
impl<W:Write> Write for Count<'_,W>{fn write(&mut self,b:&[u8])->io::Result<usize>{checkpoint(self.1)?;let n=self.0.write(b)?;self.2+=n as u64;let mut p=self.1.lock().unwrap();p.output=p.output.max(self.2);Ok(n)}fn flush(&mut self)->io::Result<()>{self.0.flush()}}
impl<W:Seek> Seek for Count<'_,W>{fn seek(&mut self,s:io::SeekFrom)->io::Result<u64>{self.2=self.0.seek(s)?;Ok(self.2)}}
pub fn parent(p:&Path)->&Path{p.parent().filter(|v|!v.as_os_str().is_empty()).unwrap_or(Path::new("."))}
pub fn leaf(p:&Path)->String{p.file_name().unwrap_or_default().to_string_lossy().into_owned()}
pub fn kind(p:&Path)->String{let s=leaf(p).to_lowercase();for ext in [".tar.gz",".tar.bz2",".tar.xz",".tar.zst"]{if s.ends_with(ext){return ext[1..].into()}}p.extension().unwrap_or_default().to_string_lossy().to_lowercase()}
pub fn stem(p:&Path)->String{let n=leaf(p);let k=kind(p);if k.is_empty(){return n}
 // 나눠진 RAR의 '사진.part1.rar'는 '사진'이 이름입니다.
 if k=="rar"{if let Some((a,b))=n[..n.len()-4].rsplit_once('.'){if !a.is_empty()&&b.get(..4).is_some_and(|x|x.eq_ignore_ascii_case("part"))&&b.len()>4&&b[4..].bytes().all(|c|c.is_ascii_digit()){return a.into()}}}
 n.get(..n.len().saturating_sub(k.len()+1)).filter(|s|!s.is_empty()).unwrap_or("압축 해제").into()}
pub fn human(v:u64)->String{let mut f=v as f64;for u in ["B","KB","MB","GB","TB"]{if f<1024.||u=="TB"{return if u=="B"{format!("{v} B")}else{format!("{f:.2} {u}")}}f/=1024.}unreachable!()}
pub fn ratio(size:u64,packed:u64)->String{if size==0{"—".into()}else{{let v=100.-100.*packed as f64/size as f64;if v.abs()<0.05&&v!=0.{format!("{v:.3}%")}else{format!("{v:.1}%")}}}}
pub fn is_zip(k:&str)->bool{matches!(k,"zip"|"jar"|"apk"|"zipx")}
pub fn matches_ext(name:&str,w:&str)->bool{let e=kind(Path::new(name));!e.is_empty()&&w.split(|c:char|c.is_whitespace()||c==','||c==';').any(|s|s.trim_start_matches('.').eq_ignore_ascii_case(&e))}
pub fn digest(path:&Path,j:&Job)->Result<String>{let f=File::open(path)?;stage(j,"SHA-256 계산",f.metadata()?.len(),1);begin(j,&leaf(path),f.metadata()?.len());let mut h=Sha256::new();io::copy(&mut Meter(f,j),&mut h)?;Ok(format!("{:x}",h.finalize()))}
// ── 파일이 많을 때 동시에 처리하는 도우미 ──
// 이 크기 이하만 여러 개를 함께 처리하고, 큰 파일은 기존처럼 하나씩 처리합니다.
const SMALL:u64=1<<20;
/// 계산이 대부분인 조각 작업은 파일을 많이 여는 작업보다 스레드를 더 씁니다.
fn cores(s:&Settings)->usize{if s.purpose==5{1}else{std::thread::available_parallelism().map_or(1,usize::from).clamp(1,16)}}
fn workers(s:&Settings)->usize{if s.purpose==5{1}else{std::thread::available_parallelism().map_or(1,usize::from).clamp(1,8)}}
// work는 여러 스레드에서 실행하고 sink는 호출한 스레드에서 항상 원래 순서대로 실행합니다.
// batch는 스레드가 한 번에 가져가는 개수입니다.
fn ordered<T:Sync,R:Send>(items:&[T],n:usize,batch:usize,j:&Job,work:impl Fn(&T)->Result<R>+Sync,mut sink:impl FnMut(&T,R)->Result<()>)->Result<()>{
 let batches:Vec<&[T]>=items.chunks(batch).collect();let n=n.min(batches.len());
 if n<=1{for x in items{checkpoint(j)?;sink(x,work(x)?)?;}return Ok(())}
 struct Line<R>{state:Mutex<(BTreeMap<usize,Result<Vec<R>>>,usize)>,bell:Condvar,stop:AtomicBool,next:AtomicUsize}
 struct Closing<'a,R>(&'a Line<R>);
 impl<R> Drop for Closing<'_,R>{fn drop(&mut self){self.0.stop.store(true,SeqCst);drop(self.0.state.lock());self.0.bell.notify_all();}}
 let line=Line{state:Mutex::new((BTreeMap::new(),0)),bell:Condvar::new(),stop:AtomicBool::new(false),next:AtomicUsize::new(0)};
 std::thread::scope(|scope|{
  let _closing=Closing(&line);
  for _ in 0..n{scope.spawn(||loop{
   let i=line.next.fetch_add(1,SeqCst);if i>=batches.len(){return}
   {let mut g=line.state.lock().unwrap();while i>=g.1+n*2&&!line.stop.load(SeqCst){g=line.bell.wait(g).unwrap();}}
   if line.stop.load(SeqCst){return}
   let r=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||batches[i].iter().map(|x|{checkpoint(j)?;work(x)}).collect::<Result<Vec<_>>>())).unwrap_or_else(|_|Err(anyhow!("작업 처리 오류 · 원본을 확인하세요")));
   line.state.lock().unwrap().0.insert(i,r);line.bell.notify_all();
  });}
  for (i,group) in batches.iter().enumerate(){
   let r={let mut g=line.state.lock().unwrap();loop{if let Some(r)=g.0.remove(&i){g.1=i+1;break r}g=line.bell.wait(g).unwrap();}};
   line.bell.notify_all();for (x,r) in group.iter().zip(r?){sink(x,r)?;}
  }
  Ok(())
 })
}
// 한 번 연 파일을 여러 스레드가 각자의 위치에서 읽습니다.
#[derive(Clone)]
struct Shared{file:Arc<File>,pos:u64,len:u64}
impl Shared{fn new(f:File)->io::Result<Self>{let len=f.metadata()?.len();Ok(Self{file:Arc::new(f),pos:0,len})}}
impl Read for Shared{fn read(&mut self,b:&mut[u8])->io::Result<usize>{use std::os::windows::fs::FileExt;let n=self.file.seek_read(b,self.pos)?;self.pos+=n as u64;Ok(n)}}
impl Seek for Shared{fn seek(&mut self,s:io::SeekFrom)->io::Result<u64>{let to=match s{io::SeekFrom::Start(v)=>Some(v),io::SeekFrom::Current(v)=>self.pos.checked_add_signed(v),io::SeekFrom::End(v)=>self.len.checked_add_signed(v)};self.pos=to.ok_or_else(||io::Error::from(io::ErrorKind::InvalidInput))?;Ok(self.pos)}}
/// 압축파일 목록처럼 잘게 나눠 읽는 것을 모아 한 번에 읽습니다. 이어지거나 가까운 곳은 64KiB, 멀리 건너뛴 곳은 4KiB씩 가져옵니다.
struct Ahead{file:Shared,at:u64,buf:Vec<u8>,#[cfg(test)]asked:usize}
const AHEAD:usize=64<<10;
impl Ahead{fn new(file:Shared)->Self{Self{file,at:0,buf:vec![],#[cfg(test)]asked:0}}fn open(p:&Path)->Result<Self>{Ok(Self::new(Shared::new(File::open(p)?)?))}}
// 같은 파일을 다른 스레드에서 읽을 때는 모아 둔 것을 복사하지 않고 새로 시작합니다.
impl Clone for Ahead{fn clone(&self)->Self{Self::new(self.file.clone())}}
impl Read for Ahead{fn read(&mut self,b:&mut[u8])->io::Result<usize>{
 let pos=self.file.pos;let end=self.at+self.buf.len()as u64;
 if pos<self.at||pos>=end{
  #[cfg(test)]{self.asked+=1;}
  if b.len()>=AHEAD{return self.file.read(b)}
  let near=pos>=self.at&&pos-end<=AHEAD as u64;let mut buf=std::mem::take(&mut self.buf);buf.resize(if near{AHEAD}else{4096},0);
  let n=self.file.read(&mut buf)?;self.file.pos=pos;buf.truncate(n);self.buf=buf;self.at=pos;
 }
 let from=(pos-self.at)as usize;let n=b.len().min(self.buf.len()-from);b[..n].copy_from_slice(&self.buf[from..from+n]);self.file.pos+=n as u64;Ok(n)}}
impl Seek for Ahead{fn seek(&mut self,s:io::SeekFrom)->io::Result<u64>{self.file.seek(s)}}
// Windows 장치 이름과 경로 별칭을 포함한 경로 이탈 차단
pub fn clean(s:&str)->Result<String>{
 let name=s.replace('\\',"/");let name=name.trim_end_matches('/');ensure!(!name.is_empty()&&name.len()<32000&&name.split('/').count()<256,"잘못된 경로");
 for c in name.split('/') {let b=c.split('.').next().unwrap().trim().to_ascii_uppercase();ensure!(!c.is_empty()&&!c.ends_with([' ','.'])&&!c.chars().any(|v|v.is_control()||"<>:\"|?*".contains(v))&&!matches!(b.as_str(),"CON"|"NUL"|"AUX"|"PRN"|"CONIN$"|"CONOUT$")&&!((b.starts_with("COM")||b.starts_with("LPT"))&&b.chars().count()==4&&"0123456789¹²³".contains(b.chars().last().unwrap())),"위험하거나 지원하지 않는 경로: {s}");}Ok(name.to_owned())
}
fn reparse(m:&fs::Metadata)->bool{use std::os::windows::fs::MetadataExt;m.file_attributes()&0x400!=0}
// 폴더마다 한 번만 검사합니다. 풀기 전과 저장 직전에 각각 새로 만들어 두 번 확인합니다.
#[derive(Default)]
struct Dirs{safe:HashSet<PathBuf>,missing:HashSet<PathBuf>}
impl Dirs{
 // 안전한 폴더면 true, 아직 없으면 false, 연결 폴더나 파일이면 오류입니다.
 fn check(&mut self,p:&Path)->Result<bool>{
  if p.as_os_str().is_empty()||self.safe.contains(p){return Ok(true)}if self.missing.contains(p){return Ok(false)}
  if let Some(up)=p.parent(){if !self.check(up)?{self.missing.insert(p.into());return Ok(false)}}
  match fs::symlink_metadata(p){Ok(m)=>{ensure!(m.is_dir()&&!reparse(&m),"연결 또는 잘못된 폴더: {}",p.display());self.safe.insert(p.into());Ok(true)}
  Err(e) if e.kind()==io::ErrorKind::NotFound=>{self.missing.insert(p.into());Ok(false)},Err(e)=>Err(e.into())}
 }
 fn make(&mut self,p:&Path)->Result<()>{if !self.check(p)?{fs::create_dir_all(p)?;self.missing.clear();ensure!(self.check(p)?,"폴더를 만들 수 없습니다: {}",p.display());}Ok(())}
}
/// 임시 폴더 안에 완성된 모양으로 풀어 둔 결과. 받는 곳에 없는 가지는 폴더째 옮깁니다.
#[derive(Default)]
struct Branch{dirs:BTreeMap<String,(std::ffi::OsString,Branch)>,files:Vec<usize>,count:usize}
impl Branch{
 fn add(&mut self,rel:&Path,file:Option<usize>){
  let mut at=self;at.count+=usize::from(file.is_some());let dir=if file.is_some(){parent(rel)}else{rel};
  for c in dir.components().filter(|c|matches!(c,std::path::Component::Normal(_))){let c=c.as_os_str();at=&mut at.dirs.entry(c.to_string_lossy().to_lowercase()).or_insert_with(||(c.to_owned(),Branch::default())).1;at.count+=usize::from(file.is_some());}
  at.files.extend(file);
 }
 /// 폴더를 옮기고, 이미 있는 폴더에 섞여 하나씩 옮겨야 하는 파일을 left에 모읍니다.
 /// 백신이 안의 파일을 검사하는 중이면 잠깐 기다려 보고, 그래도 안 되면 그 폴더만 한 단계 내려가 옮깁니다.
 fn settle(&self,from:&Path,to:&Path,dirs:&mut Dirs,patience:&mut u32,left:&mut Vec<usize>,moved:&mut dyn FnMut(usize),j:&Job)->Result<()>{
  for (name,b) in self.dirs.values(){
   checkpoint(j)?;let (a,z)=(from.join(name),to.join(name));
   if missing(&z){let mut wait=10;
    let done=loop{if move_new(&a,&z).is_ok(){break true}if *patience<wait||wait>160||!missing(&z){break false}checkpoint(j)?;std::thread::sleep(Duration::from_millis(wait as u64));*patience-=wait;wait*=2;};
    if done{begin(j,&name.to_string_lossy(),0);moved(b.count);continue}
   }
   dirs.make(&z)?;b.settle(&a,&z,dirs,patience,left,moved,j)?;
  }
  left.extend(&self.files);Ok(())
 }
}
/// 긴 경로에서도 되도록 확장 경로로 바꿉니다. 램 디스크처럼 바꿀 수 없는 곳은 그대로 씁니다.
fn real(p:&Path)->PathBuf{p.canonicalize().unwrap_or_else(|_|p.into())}
fn missing(p:&Path)->bool{matches!(fs::symlink_metadata(p),Err(e) if e.kind()==io::ErrorKind::NotFound)}
/// 같은 이름이 있으면 절대 덮어쓰지 않는 이동. 긴 경로는 real로 바꾼 뒤에 넘깁니다.
fn move_new(from:&Path,to:&Path)->io::Result<()>{
 use std::os::windows::ffi::OsStrExt;
 #[link(name="kernel32")]extern "system"{fn MoveFileExW(from:*const u16,to:*const u16,flags:u32)->i32;}
 let wide=|p:&Path|p.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<u16>>();let (a,b)=(wide(from),wide(to));
 if unsafe{MoveFileExW(a.as_ptr(),b.as_ptr(),0)}==0{Err(io::Error::last_os_error())}else{Ok(())}
}
/// 다른 프로그램이 잠깐 잡고 있는 파일은 조금 기다렸다가 다시 옮깁니다.
fn patient(mut go:impl FnMut()->io::Result<()>)->io::Result<()>{
 let mut wait=10;loop{match go(){Err(e) if matches!(e.raw_os_error(),Some(5|32|33))&&wait<=640=>{std::thread::sleep(Duration::from_millis(wait));wait*=2;}r=>return r}}
}
fn safe_dirs(p:&Path)->Result<()>{Dirs::default().check(p).map(|_|())}
pub fn unique(p:&Path)->PathBuf{if !p.exists(){return p.into()}let s=p.file_stem().unwrap_or_default().to_string_lossy();let e=p.extension().map(|x|format!(".{}",x.to_string_lossy())).unwrap_or_default();for n in 2..1000000{let q=parent(p).join(format!("{s} ({n}){e}"));if !q.exists(){return q}}p.into()}

pub(crate) fn filename(raw:&[u8],fallback:&str,s:&Settings)->String{
 if s.encoding==0 {if let Ok(v)=std::str::from_utf8(raw){return v.into()}}
 let codec=match s.encoding{2=>encoding_rs::SHIFT_JIS,3=>encoding_rs::GBK,4=>return fallback.into(),_=>encoding_rs::EUC_KR};
 let (v,_,bad)=codec.decode(raw);if bad{fallback.into()}else{v.into_owned()}
}
fn stream<'a>(k:&str,f:File)->Result<Box<dyn Read>>{let r=BufReader::new(f);Ok(match k{
 "gz"|"tgz"|"tar.gz"=>Box::new(flate2::read::MultiGzDecoder::new(r)),
 "bz2"|"tbz"|"tbz2"|"tar.bz2"=>Box::new(bzip2::read::MultiBzDecoder::new(r)),
 "xz"|"txz"|"tar.xz"=>Box::new(XzReader::new(r,true)),
 "zst"|"zstd"|"tar.zst"=>Box::new(zstd::stream::read::Decoder::new(r)?),
 "tar"=>Box::new(r),_=>bail!("아직 지원하지 않는 형식입니다: {k}")})}
fn is_tar(k:&str)->bool{k.starts_with("tar")||matches!(k,"tgz"|"tbz"|"tbz2"|"txz")}
fn seven(file:File,pw:&str,s:&Settings)->Result<sz::ArchiveReader<File>>{
 let mut a=sz::ArchiveReader::new_with_memory_limit(file,sz::Password::from(pw),s.ram*1024).context("7Z 열기 실패 · 암호 또는 메모리 한도를 확인하세요")?;
 a.set_thread_count(s.threads as u32);Ok(a)
}
pub fn scan(path:&Path,s:&Settings,pw:&str,j:&Job)->Result<List>{
 let mut list=List{path:path.into(),packed:fs::metadata(path)?.len(),..Default::default()};
 stage(j,"목록 읽기",0,0);let k=kind(path);let f=File::open(path)?;
 let mut seen=BTreeSet::new();let mut push=|mut it:Item|->Result<()>{
 checkpoint(j)?;it.name=clean(&it.name)?;ensure!(!it.dir||it.size==0,"폴더에 데이터가 들어 있습니다");
 ensure!(seen.insert(it.name.to_lowercase()),"이름이 겹치는 항목: {}",it.name);
 ensure!(list.items.len()<500_000,"항목 수 제한 초과");
 list.total=list.total.checked_add(it.size).context("비정상적인 원본 용량")?;
 list.items.push(it);Ok(())};
 if k=="cab"{let a=cab::Cabinet::new(f)?;for fold in a.folder_entries(){for e in fold.file_entries(){push(Item{name:e.name().into(),size:e.uncompressed_size() as u64,method:format!("{:?}",fold.compression_type()),..Default::default()})?;}}}else if matches!(k.as_str(),"alz"|"egg"){crate::legacy::walk(f,k=="egg",s,j,|it,_|{push(it)?;Ok(false)})?;}else if is_zip(&k){
 let mut a=zip::ZipArchive::new(Ahead::new(Shared::new(f)?))?;a.validate_header_consistency()?;list.comment=String::from_utf8_lossy(a.comment()).into_owned();
 for i in 0..a.len(){let e=a.by_index_raw(i)?;
 ensure!(!e.is_symlink(),"링크 항목은 지원하지 않습니다");
 push(Item{name:filename(e.name_raw(),&e.name()?,s),dir:e.is_dir()||e.external_attributes()&16!=0,size:e.size(),packed:Some(e.compressed_size()),method:format!("{:?}",e.compression()),date:e.last_modified().map(|t|format!("{:04}-{:02}-{:02} {:02}:{:02}",t.year(),t.month(),t.day(),t.hour(),t.minute())).unwrap_or_default(),crc:format!("{:08X}",e.crc32()),attr:if e.encrypted(){"암호화".into()}else{e.unix_mode().map(|m|format!("{m:o}")).unwrap_or_default()},note:e.comment().into()})?;}
 }else if k=="7z"{let a=seven(f,pw,s)?;for e in &a.archive().files{
 ensure!(!e.is_anti_item&&e.windows_attributes&0x400==0,"지원하지 않는 링크 또는 삭제 항목");
 push(Item{name:e.name.clone(),dir:e.is_directory,size:e.size,packed:(e.compressed_size>0).then_some(e.compressed_size),method:"7Z".into(),crc:if e.has_crc{format!("{:08X}",e.crc)}else{String::new()},attr:format!("{:X}",e.windows_attributes),..Default::default()})?;}
 }else if k=="rar"{drop(f);crate::rar::list(path,pw,j,&mut push)?;list.packed=list.packed.max(list.items.iter().filter_map(|x|x.packed).sum());
 }else if k=="iso"{crate::iso::walk(&f,j,|it,_|push(it))?;
 }else if is_tar(&k){let r=stream(&k,f)?;let mut a=tar::Archive::new(r.take((s.limit<<30)+64*1024*1024));for x in a.entries()?{let e=x?;let t=e.header().entry_type();ensure!(t.is_dir()||t.is_file(),"보호를 위해 TAR 링크와 장치 파일을 차단했습니다");let raw=e.path()?.to_str().context("파일명 인코딩 오류")?.to_owned();let name=raw.trim_start_matches("./");if name.is_empty()||name=="."{continue}
 push(Item{name:name.into(),dir:t.is_dir(),size:e.size(),method:k.clone(),date:e.header().mtime().ok().and_then(|m|time::OffsetDateTime::from_unix_timestamp(m as i64).ok()).map(|t|t.date().to_string()).unwrap_or_default(),..Default::default()})?;}
 }else{let mut r=stream(&k,f)?;let size=io::copy(&mut Meter((&mut r).take((s.limit<<30)+1),j),&mut io::sink())?;ensure!(size<=s.limit<<30,"해제 용량 제한 초과");push(Item{name:stem(path),size,method:k,packed:Some(list.packed),..Default::default()})?;}
 Ok(list)
}
pub fn wanted(it:&Item,sel:&BTreeSet<String>)->bool{sel.is_empty()||sel.contains(&it.name)||it.name.match_indices('/').any(|(i,_)|sel.contains(&it.name[..i]))}
pub fn visit(list:&List,s:&Settings,pw:&str,sel:&BTreeSet<String>,j:&Job,mut cb:impl FnMut(&Item,&mut dyn Read)->Result<()>)->Result<()>{
 let f=File::open(&list.path)?;let k=kind(&list.path);
 let mut seen=0;let mut feed=|it:&Item,r:&mut dyn Read|->Result<()>{checkpoint(j)?;seen+=1;
 if wanted(it,sel){begin(j,&it.name,it.size);let mut rd=Meter(r.take(it.size.saturating_add(1)),j);cb(it,&mut rd)?;ensure!(rd.0.limit()==1,"원본 크기 불일치: {}",it.name);j.lock().unwrap().n+=1;}else if k=="7z"{io::copy(r,&mut io::sink())?;}Ok(())};
 if k=="cab"{let mut a=cab::Cabinet::new(f)?;let names:Vec<String>=a.folder_entries().flat_map(|x|x.file_entries().map(|e|e.name().to_owned())).collect();ensure!(names.len()==list.items.len(),"CAB 목록 변경");for (it,n)in list.items.iter().zip(names){ensure!(it.name==clean(&n)?,"CAB 항목 변경");if wanted(it,sel){feed(it,&mut a.read_file(&n)?)?}else{feed(it,&mut io::empty())?;}}}else if matches!(k.as_str(),"alz"|"egg"){let mut ix=0;crate::legacy::walk(f,k=="egg",s,j,|it,r|{let old=list.items.get(ix).context("목록 변경")?;ix+=1;ensure!(old.name==it.name&&old.size==it.size&&old.dir==it.dir,"항목 변경");feed(old,r)?;Ok(wanted(old,sel))})?;}else if is_zip(&k){let mut a=zip::ZipArchive::new(Ahead::new(Shared::new(f)?))?;ensure!(a.len()==list.items.len(),"압축파일이 바뀌었습니다");
 for (i,it) in list.items.iter().enumerate(){if !wanted(it,sel){feed(it,&mut io::empty())?;continue}
 let mut e=if pw.is_empty(){a.by_index(i)}else{a.by_index_decrypt(i,pw.as_bytes())}.context("ZIP 읽기 실패 · 암호와 지원 형식을 확인하세요")?;
 ensure!(clean(&filename(e.name_raw(),&e.name()?,s))?==it.name&&e.size()==it.size,"압축파일이 변경되었습니다");feed(it,&mut e)?;}
 }else if k=="7z"{let mut a=seven(f,pw,s)?;let mut err=None;let mut index:BTreeMap<_,_>=list.items.iter().map(|it|(it.name.as_str(),it)).collect();
 let res=a.for_each_entries(|e,rd|{let x=(||->Result<()>{let it=index.remove(clean(&e.name)?.as_str()).context("7Z 목록이 변경되었습니다")?;ensure!(e.size==it.size&&e.is_directory==it.dir,"7Z 항목이 변경되었습니다");feed(it,rd)})();if let Err(e)=x{err=Some(e);return Ok(false)}Ok(true)});if let Some(e)=err{return Err(e)}res?;
 }else if k=="rar"{drop(f);crate::rar::walk(&list.path,pw,j,|i|list.items.get(i).is_some_and(|x|wanted(x,sel)),|i,it,r|{let old=list.items.get(i).context("목록 변경")?;ensure!(old.name==it.name&&old.size==it.size&&old.dir==it.dir,"압축파일이 변경되었습니다");feed(old,r)})?;
 }else if k=="iso"{let mut i=0;crate::iso::walk(&f,j,|it,r|{let old=list.items.get(i).context("목록 변경")?;i+=1;ensure!(old.name==it.name&&old.size==it.size&&old.dir==it.dir,"압축파일이 변경되었습니다");feed(old,r)})?;
 }else if is_tar(&k){let mut a=tar::Archive::new(stream(&k,f)?);let mut i=0;for x in a.entries()?{let mut e=x?;let name=e.path()?.to_string_lossy().trim_start_matches("./").to_owned();if name.is_empty()||name=="."{continue}
 let it=list.items.get(i).context("목록 변경")?;ensure!(clean(&name)?==it.name,"파일명 불일치");i+=1;feed(it,&mut e)?;}
 let mut r=a.into_inner();io::copy(&mut r.by_ref().take(1<<20),&mut io::sink())?;
 }else{feed(&list.items[0],&mut stream(&k,f)?)?;}
 ensure!(seen==list.items.len(),"압축파일 항목 누락");Ok(())
}
// ZIP은 항목이 서로 독립적이라 작은 파일을 여러 개 동시에 풉니다. 확인 항목은 visit와 같습니다.
fn visit_zip<R:Send>(list:&List,s:&Settings,pw:&str,sel:&BTreeSet<String>,j:&Job,work:impl Fn(usize,&Item,&mut dyn Read)->Result<R>+Sync,mut sink:impl FnMut(usize,R)->Result<()>)->Result<()>{
 let file=Shared::new(File::open(&list.path)?)?;let a=zip::ZipArchive::new(Ahead::new(file.clone()))?;ensure!(a.len()==list.items.len(),"압축파일이 바뀌었습니다");
 // 스레드가 쓰던 것을 돌려 써서, 이웃한 작은 파일은 한 번 읽은 자리에서 이어 풉니다.
 let spare=Mutex::new(vec![]);
 let one=|&i:&usize|->Result<R>{let it=&list.items[i];let taken=spare.lock().unwrap().pop();let mut a=taken.unwrap_or_else(||a.clone());
 let r={
 let mut e=if pw.is_empty(){a.by_index(i)}else{a.by_index_decrypt(i,pw.as_bytes())}.context("ZIP 읽기 실패 · 암호와 지원 형식을 확인하세요")?;
 ensure!(clean(&filename(e.name_raw(),&e.name()?,s))?==it.name&&e.size()==it.size,"압축파일이 변경되었습니다");
 begin(j,&it.name,if it.size>=HUGE{it.size}else{0});
 let run=|r:&mut dyn Read|->Result<R>{let mut rd=Meter(r.take(it.size.saturating_add(1)),j);let r=work(i,it,&mut rd)?;ensure!(rd.0.limit()==1,"원본 크기 불일치: {}",it.name);j.lock().unwrap().n+=1;Ok(r)};
 if it.size>=HUGE&&workers(s)>1&&e.compression()==zip::CompressionMethod::Deflated&&!e.encrypted(){if let Some(start)=e.data_start(){
  let job=Joined{file:&file,start,packed:e.compressed_size(),size:e.size(),crc:e.crc32(),threads:cores(s),j};
  if job.fits()?{return std::thread::scope(|scope|{let (tx,rx)=std::sync::mpsc::sync_channel(4);scope.spawn(||{let tx=tx;job.run(&tx)});
   let mut r=Handed{rx,now:vec![],at:0,given:0,rest:None,slow:&mut e};let r=run(&mut r);r})}
 }}
 run(&mut e)?};spare.lock().unwrap().push(a);Ok(r)};
 let (small,big):(Vec<usize>,Vec<usize>)=(0..list.items.len()).filter(|&i|wanted(&list.items[i],sel)).partition(|&i|list.items[i].size<=SMALL);
 ordered(&small,workers(s),(small.len()/workers(s)/4).clamp(4,50),j,one,|&i,r|sink(i,r))?;
 // 중간 크기는 파일 몇 개를 함께, 아주 큰 파일은 하나씩 처리하되 안에서 조각을 나눕니다.
 let (huge,mid):(Vec<usize>,Vec<usize>)=big.into_iter().partition(|&i|list.items[i].size>=HUGE);
 ordered(&mid,workers(s).min(4),1,j,one,|&i,r|sink(i,r))?;ordered(&huge,1,1,j,one,|&i,r|sink(i,r))
}
/// 이 크기부터는 파일 하나 안에서 조각을 나눠 풉니다.
const HUGE:u64=16<<20;
/// 온기집처럼 독립된 1MiB 조각을 이어 붙여 만든 Deflate를 동시에 풉니다.
/// 조각 위치는 파일에 적혀 있지 않아 경계 표시(00 00 FF FF)를 찾아 미리 풀어 보고, 처음부터 빈틈없이 이어진 것만 씁니다.
struct Joined<'a>{file:&'a Shared,start:u64,packed:u64,size:u64,crc:u32,threads:usize,j:&'a Job}
enum Hand{Data(Vec<u8>),Slow,Done}
struct Solved{end:u64,out:Vec<u8>,hash:crc32fast::Hasher,last:bool}
fn marks(v:&[u8],base:u64,out:&mut Vec<u64>){let mut i=3;while i<v.len(){match v[i]{255=>{if v[i-1]==255&&v[i-2]==0&&v[i-3]==0{out.push(base+i as u64+1);i+=4}else{i+=1}}0=>i+=1,_=>i+=4}}}
impl Joined<'_>{
 fn read(&self,from:u64,to:u64,v:&mut Vec<u8>)->Result<()>{v.resize((to-from)as usize,0);let mut r=self.file.clone();r.seek(io::SeekFrom::Start(self.start+from))?;r.read_exact(v)?;Ok(())}
 /// 첫 조각이 정확히 1MiB에서 끝나는지만 가볍게 봅니다. 다른 프로그램이 만든 대부분의 ZIP은 여기서 걸러집니다.
 fn fits(&self)->Result<bool>{
  let mut v=vec![];self.read(0,self.packed.min(PIECE+4096),&mut v)?;let mut at=vec![0];marks(&v,0,&mut at);if at.len()<2{return Ok(false)}
  if *at.last().unwrap()<self.packed{at.push(v.len()as u64);}Ok(self.solve(&at,0)?.is_some())
 }
 fn solve(&self,at:&[u64],k:usize)->Result<Option<Solved>>{BENCH.with_borrow_mut(|(raw,_)|{
  let mut z=flate2::Decompress::new(false);let mut out=Vec::with_capacity(PIECE as usize+1);
  for w in at[k..].windows(2){if w[1]-at[k]>PIECE+(1<<16){return Ok(None)}self.read(w[0],w[1],raw)?;
   let before=z.total_in();let Ok(state)=z.decompress_vec(raw,&mut out,flate2::FlushDecompress::Sync)else{return Ok(None)};
   let last=matches!(state,flate2::Status::StreamEnd);let end=at[k]+z.total_in();
   if out.len()as u64>PIECE||!last&&z.total_in()-before!=raw.len()as u64{return Ok(None)}
   if last||out.len()as u64==PIECE{let mut hash=crc32fast::Hasher::new();hash.update(&out);return Ok(Some(Solved{end,out,hash,last}))}
  }Ok(None)})}
 fn run(&self,tx:&std::sync::mpsc::SyncSender<Hand>){
  // 오류와 취소는 기존 방식으로 다시 읽을 때 같은 이유로 드러납니다.
  let _=tx.send(match self.pieces(tx){Ok(true)=>Hand::Done,_=>Hand::Slow});
 }
 fn pieces(&self,tx:&std::sync::mpsc::SyncSender<Hand>)->Result<bool>{
  const PART:u64=4<<20;let spans:Vec<u64>=(0..self.packed.div_ceil(PART)).map(|i|i*PART).collect();let mut at=vec![0];let limit=self.size.div_ceil(PIECE)as usize*2+16;
  ordered(&spans,self.threads,1,self.j,|&p|{BENCH.with_borrow_mut(|(raw,_)|{let from=p.saturating_sub(3);self.read(from,(p+PART).min(self.packed),raw)?;let mut v=vec![];marks(raw,from,&mut v);Ok(v)})},|_,v|{at.extend(v);ensure!(at.len()<=limit,"조각이 아닙니다");Ok(())})?;
  if at.last()!=Some(&self.packed){at.push(self.packed);}
  let order:Vec<usize>=(0..at.len()-1).collect();let (mut next,mut total,mut last)=(0,0,false);let mut all=crc32fast::Hasher::new();
  ordered(&order,self.threads,1,self.j,|&k|self.solve(&at,k),|&k,v|{
   // 자료 안에 우연히 들어 있던 표시에서 시작한 결과는 버립니다.
   if last||at[k]!=next{return Ok(())}let v=v.context("조각이 아닙니다")?;
   next=v.end;total+=v.out.len()as u64;last=v.last;all.combine(&v.hash);ensure!(total<=self.size,"조각이 아닙니다");
   // 마지막 묶음은 전체 CRC까지 맞은 뒤에만 넘깁니다.
   if last{ensure!(total==self.size&&next==self.packed&&all.clone().finalize()==self.crc,"조각이 아닙니다");}
   tx.send(Hand::Data(v.out)).map_err(|_|anyhow!("받는 쪽이 멈췄습니다"))})?;Ok(last)
 }
}
/// 동시에 푼 조각을 차례로 내주고, 조각이 아니면 남은 부분을 기존 방식으로 이어서 읽습니다.
struct Handed<'a>{rx:std::sync::mpsc::Receiver<Hand>,now:Vec<u8>,at:usize,given:u64,rest:Option<bool>,slow:&'a mut dyn Read}
impl Read for Handed<'_>{fn read(&mut self,b:&mut[u8])->io::Result<usize>{
 loop{match self.rest{Some(true)=>return Ok(0),Some(false)=>return self.slow.read(b),None=>()}
  if self.at<self.now.len(){let n=b.len().min(self.now.len()-self.at);b[..n].copy_from_slice(&self.now[self.at..self.at+n]);self.at+=n;self.given+=n as u64;return Ok(n)}
  match self.rx.recv(){Ok(Hand::Data(v))=>{self.now=v;self.at=0;}Ok(Hand::Done)=>self.rest=Some(true),
   _=>{if io::copy(&mut (&mut *self.slow).take(self.given),&mut io::sink())?!=self.given{return Err(io::ErrorKind::UnexpectedEof.into())}self.rest=Some(false);}}}
}}
pub fn verify(list:&List,s:&Settings,pw:&str,j:&Job)->Result<()>{verify_with(list,s,pw,j,&Default::default())}
/// 저장된 조각을 다시 읽어 풀고 확인합니다. 조각이 빈틈없이 이어지고 끝 표시가 맞으면 전체를 한 줄기로 푼 것과 같습니다.
struct Check<'a>{it:&'a Item,start:u64,crc:u32,stored:bool,pieces:&'a [Piece]}
fn check_pieces(file:&Shared,list:&[Check],s:&Settings,j:&Job)->Result<()>{
 let mut spots=vec![];for (k,c) in list.iter().enumerate(){let mut at=c.start;for (i,p) in c.pieces.iter().enumerate(){spots.push((k,i,at));at+=p.len as u64;}}
 let mut all=crc32fast::Hasher::new();
 ordered(&spots,cores(s),1,j,|&(k,i,at)|{let (c,p)=(&list[k],list[k].pieces[i]);let n=piece_size(c.it.size,i);BENCH.with_borrow_mut(|(raw,_)|{raw.resize(p.len as usize,0);let mut r=file.clone();r.seek(io::SeekFrom::Start(at))?;r.read_exact(raw)?;let mut h=crc32fast::Hasher::new();
  let good=if c.stored{h.update(raw);raw.len()==n}else{let mut z=flate2::Decompress::new(false);let mut out=Vec::with_capacity(n+1);let end=z.decompress_vec(raw,&mut out,flate2::FlushDecompress::Sync)?;h.update(&out);
   !matches!(end,flate2::Status::StreamEnd)&&out.len()==n&&z.total_in()==raw.len()as u64};
  ensure!(good&&h.clone().finalize()==p.crc,"결과 검사 실패 · checksum");Ok(h)})},
 |&(k,i,at),h|{let c=&list[k];if i==0{begin(j,&c.it.name,c.it.size);}all.combine(&h);advance(j,piece_size(c.it.size,i));
  if i+1==c.pieces.len(){if !c.stored{let mut tail=[0;2];let mut r=file.clone();r.seek(io::SeekFrom::Start(at+c.pieces[i].len as u64))?;r.read_exact(&mut tail)?;ensure!(tail==[3,0],"결과 검사 실패 · checksum");}
   ensure!(std::mem::take(&mut all).finalize()==c.crc,"결과 검사 실패 · checksum");j.lock().unwrap().n+=1;}Ok(())})
}
fn verify_with(list:&List,s:&Settings,pw:&str,j:&Job,pieces:&Pieces)->Result<()>{
 ensure!(list.total<=s.limit<<30,"검사 용량 제한 초과");stage(j,"무결성 검사",list.total,list.items.len());
 if is_zip(&kind(&list.path)){
 let mut rest=BTreeSet::new();
 if !pieces.is_empty(){let file=Shared::new(File::open(&list.path)?)?;let mut a=zip::ZipArchive::new(Ahead::new(file.clone()))?;ensure!(a.len()==list.items.len(),"압축파일이 바뀌었습니다");
  let mut checks=vec![];
  for (i,it) in list.items.iter().enumerate(){
   if let Some(v)=pieces.get(&it.name){let e=a.by_index_raw(i)?;let stored=e.compression()==zip::CompressionMethod::Stored;
    // 저장 방식으로 바뀐 항목 등은 아래의 일반 검사로 넘깁니다.
    let whole=(stored||e.compression()==zip::CompressionMethod::Deflated)&&!e.encrypted()&&e.size()==it.size&&v.len()as u64==it.size.div_ceil(PIECE)&&e.compressed_size()==v.iter().map(|p|p.len as u64).sum::<u64>()+if stored{0}else{2};
    if let Some(start)=e.data_start().filter(|_|whole){checks.push(Check{it,start,crc:e.crc32(),stored,pieces:v});continue}}
   // 폴더를 넣으면 그 안의 파일까지 다시 고르게 되고, 폴더에는 검사할 내용이 없습니다.
   if it.dir{j.lock().unwrap().n+=1;}else{rest.insert(it.name.clone());}}
  check_pieces(&file,&checks,s,j)?;
  if rest.is_empty(){return Ok(())}}
 return visit_zip(list,s,pw,&rest,j,|_,_,r|{io::copy(r,&mut io::sink())?;Ok(())},|_,_|Ok(()))}
 visit(list,s,pw,&Default::default(),j,|_,r|{io::copy(r,&mut io::sink())?;Ok(())})
}
pub fn destination(list:&List,base:&Path,mode:usize)->PathBuf{
 let mut roots=list.items.iter().map(|it|it.name.split('/').next().unwrap());let first=roots.next();
 if mode==2||mode==1&&roots.any(|x|Some(x)!=first){base.join(stem(&list.path))}else{base.to_owned()}
}
pub fn extract(list:&List,base:&Path,sel:&BTreeSet<String>,s:&Settings,pw:&str,j:&Job)->Result<String>{extract_as(list,base,None,sel,s,pw,j)}
/// root가 있으면 압축파일 안의 맨 위 폴더를 그 이름으로 바꿔 풉니다.
pub fn extract_as(list:&List,base:&Path,root:Option<&str>,sel:&BTreeSet<String>,s:&Settings,pw:&str,j:&Job)->Result<String>{
 ensure!(base.is_absolute(),"절대 경로를 선택하세요");safe_dirs(base)?;
 let total:u64=list.items.iter().filter(|x|wanted(x,sel)).map(|x|x.size).sum();
 ensure!(total<=s.limit<<30&& (kind(&list.path)!="7z"||list.total<=s.limit<<30),"설정한 해제 용량 제한을 초과합니다");
 let near=base.ancestors().find(|p|p.is_dir()).context("대상 폴더를 확인하세요")?;let rel=|p:&Path|->PathBuf{p.strip_prefix(near).unwrap_or(p).components().collect()};
 let tmp=tempfile::Builder::new().prefix(".ongi-").tempdir_in(near)?;
 let mut from=list.path.as_os_str().to_os_string();from.push(":Zone.Identifier");let zone_data=match File::open(&from){Ok(f)=>{let mut b=vec![];f.take(65536).read_to_end(&mut b)?;Some(b)},Err(e) if e.kind()==io::ErrorKind::NotFound=>None,Err(e)=>return Err(e.into())};
 // 저장할 이름은 원래 순서대로 먼저 정하고, 파일 쓰기만 여러 개를 동시에 합니다.
 let mut outs:Vec<Option<PathBuf>>=vec![None;list.items.len()];let mut folders=vec![];let mut skipped=0;let mut reserved=HashSet::new();let mut dirs=Dirs::default();
 stage(j,"받는 곳 확인하는 중",0,list.items.iter().filter(|x|wanted(x,sel)).count());
 for (i,it) in list.items.iter().enumerate().filter(|(_,x)|wanted(x,sel)){
 checkpoint(j)?;j.lock().unwrap().n+=1;let name=clean(&it.name)?;let mut out=base.join(match (root,name.split_once('/')){(Some(r),Some((_,rest)))=>format!("{r}/{rest}"),(Some(r),None)=>r.into(),_=>name});let known=dirs.check(parent(&out))?;
 if it.dir {dirs.check(&out)?;folders.push(out);continue}
 let exists=known&&out.exists();
 if matches_ext(&it.name,&s.exclude)||exists&&s.collision==1 {skipped+=1;continue}
 ensure!(out!=list.path,"원본 압축파일과 같은 경로입니다");
 if exists&&s.collision!=2{out=unique(&out)}
 ensure!(reserved.insert(out.to_string_lossy().to_lowercase()),"결과 이름 충돌. 빈 폴더에 풀어 주세요");outs[i]=Some(out);}
 // 임시 폴더 안에 완성된 모양으로 풀어 두었다가, 새로 생길 폴더는 통째로 옮깁니다.
 let tree=real(tmp.path()).join("tree");let near=real(near);fs::create_dir(&tree)?;
 let mut branch=Branch::default();let plan:Vec<Option<PathBuf>>=outs.iter().enumerate().map(|(i,o)|o.as_ref().map(|o|{let p=rel(o);branch.add(&p,Some(i));p})).collect();
 {let mut made=HashSet::new();for p in plan.iter().flatten().map(|p|parent(p).to_path_buf()).chain(folders.iter().map(|f|{let p=rel(f);branch.add(&p,None);p})){checkpoint(j)?;if !made.contains(&p){fs::create_dir_all(tree.join(&p))?;made.insert(p);}}}
 stage(j,"압축 풀기",total,list.items.iter().filter(|x|wanted(x,sel)).count());
 let write=|i:usize,r:&mut dyn Read,big:bool|->Result<()>{
 let p=tree.join(plan[i].as_ref().context("임시 파일 누락")?);let mut f=File::create_new(&p)?;
 if big{let mut buffer=BufWriter::with_capacity(262144,&mut f);io::copy(r,&mut buffer)?;buffer.flush()?;}else{let mut v=vec![];r.read_to_end(&mut v)?;f.write_all(&v)?;}
 // 파일을 바로 닫아 백신 검사와 저장이 동시에 진행되게 합니다.
 drop(f);
 // 다운로드 파일의 보안 구역 표시는 복원된 파일에도 유지합니다.
 if let Some(zone)=zone_data.as_ref(){let mut dest=p.as_os_str().to_os_string();dest.push(":Zone.Identifier");fs::write(dest,zone).context("인터넷 출처 정보를 보존할 수 없습니다")?;}
 Ok(())};
 let threads=workers(s);let mut count=0;
 if is_zip(&kind(&list.path)){
 visit_zip(list,s,pw,sel,j,|i,it,r|{if outs[i].is_none(){io::copy(r,&mut io::sink())?;return Ok(0)}write(i,r,it.size>SMALL)?;Ok(1)},|_,n|{count+=n;Ok(())})?;
 }else{
 // 순서대로만 읽을 수 있는 형식은 읽기는 하나, 저장은 여러 스레드가 맡습니다.
 let places:BTreeMap<&str,usize>=list.items.iter().enumerate().filter(|(i,_)|outs[*i].is_some()).map(|(i,it)|(it.name.as_str(),i)).collect();
 let (tx,rx)=std::sync::mpsc::sync_channel::<(usize,Vec<u8>)>(threads*4);let rx=Mutex::new(rx);let done=AtomicUsize::new(0);let failed=Mutex::new(None::<anyhow::Error>);
 let fail=||failed.lock().unwrap().take();
 let read=std::thread::scope(|scope|{
 if threads>1{for _ in 0..threads{scope.spawn(||loop{let m=rx.lock().unwrap().recv();let Ok((i,v))=m else{return};match write(i,&mut v.as_slice(),false){Ok(())=>{done.fetch_add(1,SeqCst);},Err(e)=>{failed.lock().unwrap().get_or_insert(e);}}});}}
 let tx=tx;visit(list,s,pw,sel,j,|it,r|{
 if let Some(e)=fail(){return Err(e)}
 let Some(&i)=places.get(it.name.as_str())else{io::copy(r,&mut io::sink())?;return Ok(())};
 if threads>1&&it.size<=SMALL{let mut v=Vec::with_capacity(it.size as usize);r.read_to_end(&mut v)?;tx.send((i,v)).map_err(|_|anyhow!("저장 작업이 중단되었습니다"))?;}else{write(i,r,it.size>SMALL)?;done.fetch_add(1,SeqCst);}
 Ok(())})});
 read?;if let Some(e)=fail(){return Err(e)}count=done.into_inner();
 }
 checkpoint(j)?;let old=Mutex::new(vec![]);let created=AtomicUsize::new(0);ensure!(count==branch.count,"압축파일 항목 누락");
 stage(j,"마무리하는 중",0,count);
 let result=(||->Result<()>{let mut dirs=Dirs::default();dirs.make(&near)?;let mut left=vec![];
 branch.settle(&tree,&near,&mut dirs,&mut 3000,&mut left,&mut |n|{created.fetch_add(n,SeqCst);j.lock().unwrap().n+=n;},j)?;
 // 파일마다 자기 백업만 만들고 바꾸므로 함께 처리해도 됩니다. 되돌리기는 모든 스레드가 멈춘 뒤에 합니다.
 // 압축파일 안에 백업과 같은 이름이 있으면 서로 부딪칠 수 있어 하나씩 처리합니다.
 let alone=s.collision==2&&left.iter().any(|&i|list.items[i].name.contains(".ongi-backup"));
 // 한 폴더를 여러 스레드가 함께 고치면 서로 기다리느라 느려지므로 폴더별로 나눠 맡습니다.
 let groups:Vec<&[usize]>=left.chunk_by(|&a,&b|plan[a].as_deref().map(parent)==plan[b].as_deref().map(parent)).flat_map(|g|g.chunks(128)).collect();
 ordered(&groups,if alone{1}else{cores(s)},1,j,|g|{for &i in *g{checkpoint(j)?;let p=plan[i].as_ref().context("임시 파일 누락")?;let (from,out)=(tree.join(p),near.join(p));begin(j,&list.items[i].name,0);
 let there=if s.collision==2{match fs::symlink_metadata(&out){Ok(m)=>Some(m),Err(e) if e.kind()==io::ErrorKind::NotFound=>None,Err(e)=>return Err(e.into())}}else{None};
 if let Some(m)=there{ensure!(m.is_file()&&!reparse(&m),"덮어쓸 수 없는 대상입니다");
 let mut backup=out.with_file_name(format!("{}.ongi-backup",leaf(&out)));
 // 이미 백업이 있으면 지우지 않고 번호를 붙여 하나 더 남깁니다.
 match patient(||fs::hard_link(&out,&backup)){Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>{backup=unique(&backup);patient(||fs::hard_link(&out,&backup))?},r=>r?}old.lock().unwrap().push((out.clone(),backup));patient(||fs::rename(&from,&out))?;}
 else{patient(||move_new(&from,&out)).map_err(|e|if e.kind()==io::ErrorKind::AlreadyExists{anyhow!("작업 중 같은 이름의 파일이 생겼습니다")}else{e.into()})?;created.fetch_add(1,SeqCst);}
 j.lock().unwrap().n+=1;}Ok(())},|_,_|Ok(()))})();let old=old.into_inner().unwrap();
 if let Err(err)=result {for (out,b) in old.into_iter().rev(){let _=fs::rename(b,out);}return Err(err.context(format!("저장 중 중단 · 새로 생성된 파일 {}개를 확인하세요",created.load(SeqCst))))}
 Ok(format!("{count}개 저장 · {skipped}개 제외 · 이전 파일 보존 {}개\n{}",old.len(),base.display()))
}

#[derive(Clone,Debug)]
pub struct Source{pub path:PathBuf,pub name:String,pub size:u64,pub dir:bool}
pub fn gather(paths:&[PathBuf],j:&Job)->Result<Vec<Source>>{gather_as(paths,true,j)}
/// 폴더 목록에서 얻은 크기가 실제와 달랐다는 표시입니다. 이때만 파일마다 정확한 정보를 다시 읽습니다.
#[derive(Debug)]
struct Stale;
impl std::fmt::Display for Stale{fn fmt(&self,f:&mut std::fmt::Formatter)->std::fmt::Result{f.write_str("압축 도중 파일 크기 변경")}}
impl std::error::Error for Stale{}
fn same_size(f:&File,x:&Source)->Result<fs::Metadata>{let m=f.metadata()?;if m.len()!=x.size{return Err(Stale.into())}Ok(m)}
/// 먼저 폴더 목록의 정보로 작업합니다. 하드 링크나 쓰는 중인 파일은 목록의 크기가 예전 값일 수 있어, 그때는 한 번만 정확하게 다시 합니다.
fn gathered<R>(paths:&[PathBuf],j:&Job,mut run:impl FnMut(Vec<Source>)->Result<R>)->Result<R>{
 match gather_as(paths,false,j).and_then(&mut run){Err(e) if e.is::<Stale>()=>run(gather(paths,j)?),r=>r}
}
fn gather_as(paths:&[PathBuf],exact:bool,j:&Job)->Result<Vec<Source>>{
 stage(j,"대상 분석",0,0);let mut sources=vec![];let mut names=BTreeSet::new();
 let mut found=vec![];for root in paths{for e in walkdir::WalkDir::new(root).follow_links(false).follow_root_links(false).into_iter(){checkpoint(j)?;ensure!(found.len()<500000,"항목 수 제한 초과");let e=e?;let m=if exact{None}else{Some(e.metadata()?)};found.push((root,e.into_path(),m));}}
 let groups:Vec<_>=found.chunks(64).collect();
 ordered(&groups,std::thread::available_parallelism().map_or(1,usize::from).min(8),1,j,|g|g.iter().map(|(_,p,m)|Ok(match m{Some(m)=>m.clone(),None=>fs::symlink_metadata(p)?})).collect::<Result<Vec<_>>>(),|g,info|{
 for ((root,p,_),m) in g.iter().zip(info){ensure!(!reparse(&m)&&(m.is_dir()||m.is_file()),"링크 또는 특수 파일: {}",p.display());
 let name=clean(p.strip_prefix(parent(root))?.to_str().context("파일명 변환 실패")?)?;
 ensure!(names.insert(name.to_lowercase()),"대상 이름 중복: {name}");
 sources.push(Source{path:p.clone(),name,size:if m.is_file(){m.len()}else{0},dir:m.is_dir()});}Ok(())})?;
 ensure!(!sources.is_empty(),"파일 또는 폴더를 추가하세요");Ok(sources)
}
pub fn classify(path:&Path)->&'static str{
 let n=leaf(path);for (what,ext) in [("문서","txt csv log xml md doc pdf rtf hwp"),("사진","jpg jpeg png webp heic gif bmp"),("동영상","mkv mp4 mov avi webm"),("음악","mp3 flac aac ogg wav"),("프로그램","exe dll msi"),("소스코드","rs cpp py c html css ts js json java"),("데이터베이스","sql db sqlite mdb"),("압축 자료","zip 7z rar gz bz2 xz docx xlsx pptx apk jar")]{if matches_ext(&n,ext){return what}}
 if path.is_dir(){"폴더"}else{"기타"}
}
fn low_gain(src:&Source)->Result<bool>{if src.size<=16{return Ok(true)}let f=File::open(&src.path)?;same_size(&f,src)?;low_gain_in(f,src.size)}
fn low_gain_in(mut f:impl Read+Seek,len:u64)->Result<bool>{
 if len<=16{return Ok(true)}
 // 확장자만으로 결정하지 않고 여러 위치에서 표본을 압축합니다. 주기적인 자료의 편향을 줄입니다.
 let mut size=0;
 // PCM 파형은 짧은 표본에서 압축 이득을 놓칠 수 있어, 작은 RIFF/WAVE는 전 구간을 시험합니다.
 let mut head=[0u8;12];f.read_exact(&mut head)?;f.rewind()?;
 if len<=4<<20 && &head[..4]==b"RIFF" && &head[8..]==b"WAVE"{
  let mut z=flate2::write::DeflateEncoder::new(Vec::new(),flate2::Compression::new(5));
  let n=io::copy(&mut f,&mut z)?;return Ok(z.finish()?.len() as u64*100>=n*99)
 }
 let mut z=flate2::write::DeflateEncoder::new(Vec::new(),flate2::Compression::fast());
 let step=if len>=1<<20{11}else{2};let chunk=32768.min(len/step);for i in 0..step{let pos=(len-chunk)/(step-1)*i;f.seek(io::SeekFrom::Start(pos))?;size+=io::copy(&mut (&mut f).take(chunk),&mut z)?;}
 Ok(z.finish()?.len() as u64*100>=size*99)
}
fn open_src<'a>(x:&Source,j:&'a Job)->Result<Meter<'a,BufReader<File>>>{
 checkpoint(j)?;begin(j,&x.name,x.size);let f=File::open(&x.path)?;same_size(&f,x)?;Ok(Meter(BufReader::with_capacity(128*1024,f),j))
}
// 작은 파일은 한 번만 열어 통째로 읽습니다. 폴더와 큰 파일은 None입니다.
fn load(x:&Source,j:&Job)->Result<Option<(fs::Metadata,Vec<u8>)>>{
 if x.dir||x.size>SMALL{return Ok(None)}
 checkpoint(j)?;begin(j,&x.name,0);let mut f=File::open(&x.path)?;let m=same_size(&f,x)?;
 let mut v=Vec::with_capacity(x.size as usize+1);f.read_to_end(&mut v)?;ensure!(v.len()as u64==x.size,"압축 중 파일 변경");Ok(Some((m,v)))
}
fn tar_pack<W:Write>(out:W,src:&[Source],s:&Settings,j:&Job)->Result<W>{
 let mut a=tar::Builder::new(out);ordered(src,workers(s),4,j,|x|load(x,j),|x,data|{checkpoint(j)?;if x.dir{a.append_dir(&x.name,&x.path)?;}else if let Some((m,v))=data{
 let mut h=tar::Header::new_gnu();h.set_metadata(&m);h.set_size(x.size);h.set_cksum();a.append_data(&mut h,&x.name,v.as_slice())?;advance(j,v.len());}else{
 let mut h=tar::Header::new_gnu();h.set_metadata(&fs::metadata(&x.path)?);h.set_size(x.size);h.set_cksum();a.append_data(&mut h,&x.name,open_src(x,j)?)?;}
 j.lock().unwrap().n+=1;Ok(())})?;Ok(a.into_inner()?)
}
fn zip_options<'a>(m:&fs::Metadata,size:u64,lev:i64,pw:&'a str)->zip::write::FileOptions<'a,'static,()>{
 let mut o=zip::write::SimpleFileOptions::default().large_file(size>=0xffff_ffff-65536);
 if let Ok(t)=m.modified(){let t=time::OffsetDateTime::from(t);if let Ok(dt)=zip::DateTime::from_date_and_time(t.year() as u16,t.month() as u8,t.day(),t.hour(),t.minute(),t.second()){o=o.last_modified_time(dt)}}
 o=if lev==0{o.compression_method(zip::CompressionMethod::Stored)}else{o.compression_method(zip::CompressionMethod::Deflated).compression_level(Some(lev))};
 if pw.is_empty(){o}else{o.with_aes_encryption(zip::AesMode::Aes256,pw)}
}
/// 이미 압축된 파일처럼 줄지 않는 자료는 0(그대로 저장)입니다.
fn zip_level(x:&Source,data:Option<&[u8]>,s:&Settings)->Result<i64>{
 let lev=s.strength();Ok(if lev>0&&s.smart&&(match data{Some(v)=>low_gain_in(io::Cursor::new(v),x.size)?,None=>low_gain(x)?}){0}else{lev})
}
fn zip_one<W:Write+Seek>(a:&mut zip::ZipWriter<W>,x:&Source,s:&Settings,pw:&str,j:&Job)->Result<()>{
 checkpoint(j)?;let data=load(x,j)?;let m=match &data{Some((m,_))=>m.clone(),None=>fs::metadata(&x.path)?};
 if x.dir{a.add_directory(&x.name,zip_options(&m,0,1,""))?;}else{
 let lev=zip_level(x,data.as_ref().map(|d|d.1.as_slice()),s)?;a.start_file(&x.name,zip_options(&m,x.size,lev,pw))?;
 if let Some((_,v))=&data{a.write_all(v)?;advance(j,v.len());}else{let n=io::copy(&mut open_src(x,j)?,a)?;ensure!(n==x.size,"압축 중 파일 변경");}}
 j.lock().unwrap().n+=1;Ok(())
}
// ── 큰 파일 하나를 조각으로 나눠 동시에 압축 ──
// 조각마다 앞 조각을 참조하지 않고 바이트 경계에서 끝나므로, 이어 붙이면 표준 Deflate 한 줄기가 됩니다.
const PIECE:u64=1<<20;
/// 압축한 조각의 길이와 원본 CRC. 결과 검사도 조각마다 동시에 할 수 있게 남겨 둡니다.
#[derive(Clone,Copy)]
struct Piece{len:u32,crc:u32}
type Pieces=BTreeMap<String,Vec<Piece>>;
/// 조각으로 나눠 처리하는 큰 파일. 수준 0은 그대로 저장입니다.
struct Large<'a>{x:&'a Source,lev:u32,file:Mutex<Option<Shared>>}
enum Unit<'a>{Group(&'a[Source]),Whole(&'a Source),Part(usize,usize)}
enum Made{Group(io::Cursor<Vec<u8>>),Whole,Part(Vec<u8>,crc32fast::Hasher,usize)}
fn piece_size(total:u64,i:usize)->usize{(total-i as u64*PIECE).min(PIECE)as usize}
// 스레드마다 읽기 공간과 압축기를 한 번만 준비해 조각마다 다시 씁니다.
type Bench=(Vec<u8>,Option<(u32,flate2::Compress)>);
thread_local!{static BENCH:std::cell::RefCell<Bench>=const{std::cell::RefCell::new((Vec::new(),None))};}
fn deflate_piece(v:&[u8],lev:u32,tool:&mut Option<(u32,flate2::Compress)>)->Result<Vec<u8>>{
 if tool.as_ref().is_none_or(|t|t.0!=lev){*tool=Some((lev,flate2::Compress::new(flate2::Compression::new(lev),false)));}
 let z=&mut tool.as_mut().unwrap().1;z.reset();let mut out=Vec::with_capacity(v.len()/2+1024);
 loop{let used=z.total_in()as usize;z.compress_vec(&v[used..],&mut out,flate2::FlushCompress::Sync)?;
  // 출력 공간이 남았을 때만 경계 표시까지 모두 나온 것입니다.
  if z.total_in()as usize==v.len()&&out.len()<out.capacity(){return Ok(out)}out.reserve(v.len()/2+1024);}
}
impl Large<'_>{
 fn open(&self)->Result<Shared>{let mut g=self.file.lock().unwrap();if let Some(f)=&*g{return Ok(f.clone())}
  let f=File::open(&self.x.path)?;same_size(&f,self.x)?;let f=Shared::new(f)?;*g=Some(f.clone());Ok(f)}
 fn piece(&self,i:usize)->Result<Made>{BENCH.with_borrow_mut(|(v,tool)|{let n=piece_size(self.x.size,i);v.resize(n,0);let mut r=self.open()?;r.seek(io::SeekFrom::Start(i as u64*PIECE))?;r.read_exact(v).context("압축 중 파일 변경")?;
  let mut h=crc32fast::Hasher::new();h.update(v);let out=if self.lev==0{std::mem::take(v)}else{deflate_piece(v,self.lev,tool)?};Ok(Made::Part(out,h,n))})}
}
// 작은 파일 묶음을 스레드마다 따로 압축한 뒤 원래 순서대로 이어 붙입니다.
fn zip_add<W:Write+Seek>(a:&mut zip::ZipWriter<W>,src:&[Source],s:&Settings,pw:&str,j:&Job)->Result<Pieces>{
 // 암호 ZIP과 Zopfli(초고압축)는 라이브러리가 한 줄기로 처리해야 해서 기존 방식을 씁니다.
 let whole=!pw.is_empty()||s.strength()>9;let big:Vec<&Source>=src.iter().filter(|x|x.size>SMALL&&!whole).collect();let mut large=vec![];
 ordered(&big,workers(s),4,j,|x|zip_level(x,None,s),|x,lev|{large.push(Large{x,lev:lev as u32,file:Mutex::new(None)});Ok(())})?;
 let mut units=vec![];let mut left=src;let mut k=0;
 while !left.is_empty(){let mut n=0;let mut bytes=0;while n<left.len()&&n<64&&left[n].size<=SMALL&&bytes<=4*SMALL{bytes+=left[n].size;n+=1;}let(g,rest)=left.split_at(n.max(1));left=rest;
  if n>0{units.push(Unit::Group(g));}else if whole{units.push(Unit::Whole(&g[0]));}else{units.extend((0..g[0].size.div_ceil(PIECE)as usize).map(|i|Unit::Part(k,i)));k+=1;}}
 let mut pieces=Pieces::new();let mut list=vec![];let mut all=crc32fast::Hasher::new();
 ordered(&units,if large.is_empty(){workers(s)}else{cores(s)},1,j,|u|match u{
  Unit::Group(g)=>{let mut part=zip::ZipWriter::new(io::Cursor::new(vec![]));for x in *g{zip_one(&mut part,x,s,pw,j)?;}Ok(Made::Group(part.finish()?))}
  Unit::Whole(_)=>Ok(Made::Whole),Unit::Part(k,i)=>large[*k].piece(*i)},
 |u,made|{checkpoint(j)?;match (u,made){
  (_,Made::Group(p))=>a.merge_archive(zip::ZipArchive::new(p)?)?,(Unit::Whole(x),_)=>zip_one(a,x,s,pw,j)?,
  (Unit::Part(k,i),Made::Part(out,h,n))=>{let Large{x,lev,file}=&large[*k];
   if *i==0{begin(j,&x.name,x.size);a.start_file(&x.name,zip_options(&fs::metadata(&x.path)?,x.size,*lev as i64,""))?;}
   // SAFETY: 막 시작한 암호 없는 항목에 완성된 조각만 차례로 씁니다. Deflate의 끝 표시는 finish가 붙입니다.
   unsafe{a.get_mut()}.context("ZIP 쓰기 오류")?.write_all(&out)?;list.push(Piece{len:out.len()as u32,crc:h.clone().finalize()});all.combine(&h);advance(j,n);
   if *i+1==x.size.div_ceil(PIECE)as usize{let f=file.lock().unwrap().take().context("압축 중 파일 변경")?;ensure!(f.file.metadata()?.len()==x.size,"압축 중 파일 변경");
    // SAFETY: 길이와 CRC는 위에서 쓴 조각 전체를 순서대로 합친 값입니다.
    unsafe{a.set_file_metadata(x.size,std::mem::take(&mut all).finalize())}?;pieces.insert(x.name.clone(),std::mem::take(&mut list));j.lock().unwrap().n+=1;}}
  _=>bail!("압축 순서 오류")}Ok(())})?;Ok(pieces)
}
fn seven_pack<W:Write+Seek>(out:W,src:&[Source],s:&Settings,pw:&str,j:&Job)->Result<()> {
 let mut a=sz::ArchiveWriter::new(out)?;
 let level=s.strength().clamp(0,9) as u32;
 let threads=s.threads.min(std::thread::available_parallelism().map_or(1,usize::from)).min((s.ram/96).max(1));
 let mut opts=if threads>1{sz::encoder_options::Lzma2Options::from_level_mt(level,threads as u32,32<<20)}else{sz::encoder_options::Lzma2Options::from_level(level)};
 let sum:u64=src.iter().map(|x|x.size).sum();
 let max_dict=((s.ram as u32/16).max(1)<<20).min(sum.max(65536).min(1<<28).next_power_of_two() as u32);
 let dict=max_dict.min((s.dict.clamp(1,64) as u32)<<20).min(((s.ram/16/threads).max(1)as u32)<<20);
 opts.set_dictionary_size(dict);
 let mut methods:Vec<sz::EncoderConfiguration>=vec![];
 if !pw.is_empty(){methods.push(sz::encoder_options::AesEncoderOptions::new(pw.into()).into());a.set_encrypt_header(true);}
 // 작은 묶음에는 묶음 크기만큼의 사전이면 충분합니다. 묶음마다 큰 메모리를 새로 준비하지 않습니다.
 let small_methods={let head=methods.clone();move|bytes:u64|{let mut v=head.clone();let need=bytes.max(65536).next_power_of_two() as u32;
 v.push(match s.alg {1=>{let mut o=sz::encoder_options::LzmaOptions::from_level(level.min(6));o.set_dictionary_size(need);o.into()},2=>sz::encoder_options::PpmdOptions::from_order_memory_size(6,16<<20).into(),_=>{let mut o=sz::encoder_options::Lzma2Options::from_level(level);o.set_dictionary_size(dict.min(need));o.into()}});Arc::new(v)}};
 methods.push(match s.alg {1=>sz::encoder_options::LzmaOptions::from_level(level.min(6)).into(),2=>sz::encoder_options::PpmdOptions::from_order_memory_size(6,16<<20).into(),_=>opts.into()});a.set_content_methods(methods);
 let files:Vec<_>=src.iter().filter(|x|!x.dir&&x.size!=0).collect();
 for x in src.iter().filter(|x|x.dir||x.size==0){/* 빈 파일로 잘못 알고 내용을 빠뜨리지 않게 확인합니다. */if !x.dir{same_size(&File::open(&x.path)?,x)?;}a.push_archive_entry(sz::ArchiveEntry::from_path(&x.path,x.name.clone()),None::<File>)?;j.lock().unwrap().n+=1;}
 let mut stored=vec![];let mut grouped=vec![];
 ordered(&files,workers(s),16,j,|x|Ok(level==0||(s.smart&&pw.is_empty()&&low_gain(x)?)),|x,store|{if store{stored.push(*x)}else{grouped.push(*x)}Ok(())})?;
 let mut files=grouped;if s.solid{files.sort_by_cached_key(|x|(classify(&x.path),kind(&x.path),x.name.clone()));}
 let mut parts=vec![];let mut left=files.as_slice();while !left.is_empty(){let mut n=1;let mut bytes=left[0].size;while s.solid && n<48 && n<left.len() && bytes.saturating_add(left[n].size)<=((s.block.clamp(1,1024)as u64)<<20){bytes+=left[n].size;n+=1;}let(part,rest)=left.split_at(n);left=rest;parts.push((part,bytes));}
 // 작은 묶음은 동시에 압축하고 원래 순서대로 기록합니다. 큰 묶음은 기존처럼 바로 기록합니다.
 ordered(&parts,workers(s),1,j,|(part,bytes)|{if *bytes>4*SMALL{return Ok(None)}
 let mut entries=vec![];let mut reads=vec![];
 for x in *part{entries.push(sz::ArchiveEntry::from_path(&x.path,x.name.clone()));let v=match load(x,j)?{Some((_,v))=>v,None=>{let mut v=vec![];let mut f=File::open(&x.path)?;same_size(&f,x)?;f.read_to_end(&mut v)?;ensure!(v.len()as u64==x.size,"압축 중 파일 변경");v}};reads.push(sz::SourceReader::new(io::Cursor::new(v)));}
 let block=sz::prepare_block(small_methods(*bytes),entries,reads)?;advance(j,*bytes as usize);Ok(Some(block))},
 |(part,_),block|{checkpoint(j)?;if let Some(b)=block{a.push_prepared_block(b)?;}else{
 let mut entries=Vec::new();let mut reads=Vec::new();
 for x in *part{entries.push(sz::ArchiveEntry::from_path(&x.path,x.name.clone()));reads.push(sz::SourceReader::new(open_src(x,j)?));}
 a.push_archive_entries(entries,reads)?;}j.lock().unwrap().n+=part.len();Ok(())})?;
 if !stored.is_empty(){ensure!(pw.is_empty(),"7Z 저장 전용 모드에서는 암호를 사용할 수 없습니다");a.set_content_methods(vec![sz::EncoderConfiguration::new(sz::EncoderMethod::COPY)]);
 ordered(&stored,workers(s),4,j,|x|Ok((sz::ArchiveEntry::from_path(&x.path,x.name.clone()),load(x,j)?)),|x,(entry,data)|{
 if let Some((_,v))=data{a.push_archive_entry(entry,Some(v.as_slice()))?;advance(j,v.len());}else{a.push_archive_entry(entry,Some(open_src(x,j)?))?;}j.lock().unwrap().n+=1;Ok(())})?;}
 a.finish()?.flush()?;Ok(())
}
// 원본을 다시 읽지 않습니다. 같은 ZIP 안에서 실제로 커진 항목만 저장 방식으로 바꿉니다.
pub(crate) fn store_expanded(path:&Path,j:&Job)->Result<Option<NamedTempFile>>{
 let mut a=zip::ZipArchive::new(Ahead::open(path)?)?;
 let mut replace=BTreeSet::new();
 for i in 0..a.len(){checkpoint(j)?;let e=a.by_index_raw(i)?;
  if !e.is_dir() && e.compressed_size()>e.size(){replace.insert(i);}
 }
 if replace.is_empty()||free_bytes(parent(path))?<path.metadata()?.len()+(8<<20){return Ok(None)}
 let mut tmp=tempfile::Builder::new().suffix(".zip").tempfile_in(parent(path))?;
 let mut w=zip::ZipWriter::new(BufWriter::new(tmp.as_file_mut()));
 stage(j,"저장 방식 비교",0,a.len());
 for i in 0..a.len(){checkpoint(j)?;
  if replace.contains(&i){
   let mut e=a.by_index(i)?;let name=e.name()?.to_string();let len=e.size();begin(j,&name,len);
   let mut o=zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
   if let Some(t)=e.last_modified(){o=o.last_modified_time(t);}
   w.start_file(name,o)?;ensure!(io::copy(&mut Meter(&mut e,j),&mut w)?==len,"저장 크기 비교 실패");
  }else{let e=a.by_index_raw(i)?;let name=e.name()?.to_string();w.raw_copy_file_rename(e,name)?;}
  j.lock().unwrap().n+=1;
 }
 w.finish()?.flush()?;
 if tmp.as_file().metadata()?.len()>=path.metadata()?.len(){return Ok(None)}
 Ok(Some(tmp))
}
fn single(src:&[Source],out:&Path,s:&Settings,pw:&str,j:&Job)->Result<String>{
 ensure!(!out.exists(),"기존 파일이 있습니다. 새 이름을 선택하세요.");let total:u64=src.iter().map(|x|x.size).sum();let k=kind(out);
 ensure!(pw.is_empty()||matches!(k.as_str(),"zip"|"7z"),"이 형식에서는 암호를 사용할 수 없습니다");
 ensure!(out.is_absolute()&&FORMATS.contains(&k.as_str()),"저장 경로와 확장자를 확인하세요");safe_dirs(parent(out))?;
 let mut tmp=tempfile::Builder::new().prefix(".ongi-").suffix(&format!(".{k}")).tempfile_in(parent(out))?;
 stage(j,"압축 중",total,src.len());
 let mut pieces=Pieces::new();let writer=Count(BufWriter::with_capacity(262144,tmp.as_file_mut()),j,0);let lev=s.strength().clamp(1,9) as u32;
 match k.as_str(){
 "zip"=>{let mut a=zip::ZipWriter::new(writer);pieces=zip_add(&mut a,src,s,pw,j)?;a.finish()?.flush()?;}
 "7z"=>seven_pack(writer,src,s,pw,j)?,
 "tar"=>tar_pack(writer,src,s,j)?.flush()?,
 "tar.gz"=>tar_pack(flate2::write::GzEncoder::new(writer,flate2::Compression::new(lev)),src,s,j)?.finish()?.flush()?,
 "tar.xz"=>tar_pack(XzWriter::new(writer,XzOptions::with_preset(lev.min(if s.ram<512{6}else{8})))?,src,s,j)?.finish()?.flush()?,
 _=>{ensure!(src.len()==1&&!src[0].dir,"이 형식에는 파일 한 개만 저장할 수 있습니다. 여러 파일은 TAR.GZ 또는 TAR.XZ를 사용하세요.");
 let mut r=open_src(&src[0],j)?;
 macro_rules! encode {($e:expr)=>{{let mut w=$e;ensure!(io::copy(&mut r,&mut w)?==total,"원본 크기 변경");w.finish()?.flush()?;}}}
 match k.as_str(){"gz"=>encode!(flate2::write::GzEncoder::new(writer,flate2::Compression::new(lev))),
 "bz2"=>encode!(bzip2::write::BzEncoder::new(writer,bzip2::Compression::new(lev))),
 "xz"=>encode!(XzWriter::new(writer,XzOptions::with_preset(lev.min(if s.ram<512{6}else{8})))?),
 "zst"=>{let mut enc=zstd::stream::write::Encoder::new(writer,lev as i32*2)?;enc.include_checksum(true)?;if s.threads>1{enc.multithread(s.threads as u32)?}encode!(enc)},_=>bail!("형식 미지원")};j.lock().unwrap().n=1;}
 }
 checkpoint(j)?;
 if k=="zip" && s.smart && pw.is_empty() && total<=256<<20 {
  if let Some(smaller)=store_expanded(tmp.path(),j)?{tmp=smaller;}
 }
 stage(j,"마무리하는 중",0,0);let packed=tmp.as_file().metadata()?.len();
 // 디스크에 확실히 저장하는 일과 결과 검사를 함께 하고, 둘 다 끝난 뒤에만 완성된 이름을 붙입니다.
 std::thread::scope(|scope|->Result<()>{let saved=scope.spawn(||tmp.as_file().sync_all());
  if s.verify&&total>=s.verify_mb.saturating_mul(1<<20){let list=scan(tmp.path(),s,pw,j)?;ensure!(list.total==total,"결과 크기 검증 실패");verify_with(&list,s,pw,j,&pieces)?;stage(j,"마무리하는 중",0,0);}
  saved.join().map_err(|_|anyhow!("저장 오류"))??;Ok(())})?;
 checkpoint(j)?;tmp.persist_noclobber(out)?;
 let split=String::new();
 Ok(format!("{}개 항목 · {} → {} · 절감 {}\n{}{}",src.len(),human(total),human(packed),ratio(total,packed),out.display(),split))
}
pub fn split_file(path:&Path,mib:u64,j:&Job)->Result<String>{
 ensure!(mib>0,"분할 크기를 확인하세요");let mut f=File::open(path)?;let len=f.metadata()?.len();let size=mib<<20;let n=len.div_ceil(size);ensure!(n<=10000,"분할 개수가 너무 많습니다");stage(j,"파일 분할",len,n as usize);
 let mut parts=vec![];for i in 1..=n{let p=path.with_file_name(format!("{}.{i:03}",leaf(path)));ensure!(!p.exists(),"기존 조각이 있습니다");let mut tmp=NamedTempFile::new_in(parent(path))?;begin(j,&leaf(&p),size);io::copy(&mut Meter((&mut f).take(size),j),&mut tmp)?;parts.push((tmp,p));j.lock().unwrap().n=i as usize;}
 checkpoint(j)?;for(t,p) in parts{t.persist_noclobber(p)?;}Ok(format!("\n분할 파일 {n}개 · 전체 파일 유지"))
}
pub fn join_file(path:&Path,out:&Path,j:&Job)->Result<String>{
 ensure!(kind(path)=="001"&&!out.exists(),"첫 번째 .001 파일과 새 출력 이름을 선택하세요");
 let mut t=NamedTempFile::new_in(parent(out))?;let mut parts=vec![];let mut total=0;
 for i in 1..=10000{let p=path.with_extension(format!("{i:03}"));if !p.exists(){break}total+=p.metadata()?.len();parts.push(p)}
 ensure!(parts.len()>=2,"분할 파일 두 개 이상이 필요합니다");stage(j,"조각 합치기",total,parts.len());
 for p in parts{begin(j,&leaf(&p),p.metadata()?.len());io::copy(&mut Meter(File::open(p)?,j),&mut t)?;j.lock().unwrap().n+=1;}
 checkpoint(j)?;
 t.persist_noclobber(out)?;Ok(format!("합치기 완료 · {} · 조각 누락 여부는 원본 해시와 확인하세요",human(total)))
}

#[cfg(windows)]
pub fn free_memory()->u64{
 #[repr(C)]struct State{len:u32,load:u32,physical:u64,avail:u64,rest:[u64;5]}
 #[link(name="kernel32")]extern "system"{fn GlobalMemoryStatusEx(p:*mut State)->i32;}
 let mut m=State{len:std::mem::size_of::<State>() as u32,load:0,physical:0,avail:0,rest:[0;5]};
 if unsafe{GlobalMemoryStatusEx(&mut m)}!=0{m.avail>>20}else{256}
}
pub fn estimate(paths:&[PathBuf],s:&Settings,j:&Job)->Result<String>{
 let v=gather(paths,j)?;let size:u64=v.iter().map(|x|x.size).sum();let mut total=0u64;let mut reduced=0u64;let mut types=BTreeSet::new();let start=Instant::now();let mut sampled=0u64;
 let step=(v.len()/80).max(1);
 for x in v.iter().step_by(step).filter(|x|!x.dir&&x.size>0).take(96){checkpoint(j)?;types.insert(classify(&x.path));let mut file=File::open(&x.path)?;
 let mut z=flate2::write::DeflateEncoder::new(Vec::new(),flate2::Compression::new(s.strength().clamp(1,9) as u32));let mut bytes=0;
 let step=if x.size>=1<<20{11}else{2};let chunk=32768.min(x.size.div_ceil(step));for i in 0..step{let pos=(x.size-chunk)/(step-1)*i;file.seek(io::SeekFrom::Start(pos))?;bytes+=io::copy(&mut (&mut file).take(chunk),&mut z)?;}
 let after=z.finish()?.len() as u64;sampled+=bytes;reduced+=x.size.saturating_mul(bytes.saturating_sub(after))/bytes.max(1);total+=x.size;}
 let frac=reduced as f64 /total.max(1) as f64;let save=(size as f64*frac)as u64;let est=size-save;
 Ok(format!("{}개 항목  ·  {}  ·  {}\n표본 예상 (Deflate 기준, 헤더 제외)   {} → {}   /   절감 {} ({})\n시간 추정 {:.2}초   ·   가용 메모리 {} MB   ·   CPU {}스레드\n추천  {}  ·  현재 형식은 유지합니다.",v.len(),human(size),types.into_iter().collect::<Vec<_>>().join(" · "),human(size),human(est),human(save),ratio(size,est),start.elapsed().as_secs_f64()*size as f64/sampled.max(1) as f64,free_memory(),std::thread::available_parallelism().map_or(1,usize::from),if frac<0.015{"ZIP 저장 위주"}else if frac>0.45{"7Z 솔리드"}else{"ZIP 일반"}))
}
pub fn create(paths:&[PathBuf],out:&Path,s:&Settings,pw:&str,j:&Job)->Result<String>{
 ensure!(!out.exists(),"기존 파일이 있습니다. 새 이름을 지정하세요.");
 gathered(paths,j,|src|create_from(paths,src,out,s,pw,j))
}
fn create_from(paths:&[PathBuf],src:Vec<Source>,out:&Path,s:&Settings,pw:&str,j:&Job)->Result<String>{
 let k=kind(out);let total:u64=src.iter().map(|x|x.size).sum();
 // 하위 폴더는 선택한 폴더 안에 있으므로 선택한 폴더만 비교해도 결과가 같습니다.
 for x in paths.iter().filter(|x|x.is_dir()){ensure!(!parent(out).canonicalize()?.starts_with(x.canonicalize()?),"압축 결과는 원본 폴더 밖에 저장하세요");}
 let mut cfg=s.clone();cfg.ram=cfg.ram.min((free_memory()/2).max(64) as usize);
 if cfg.level==2{cfg.smart=true;cfg.level=if src.iter().filter(|x|!x.dir&&x.size>0).take(12).any(|x|!low_gain(x).unwrap_or(false)){4}else{1};}
 let target=cfg.level>=5&&cfg.level<=6&&matches!(k.as_str(),"zip"|"7z");
 if !target{let mut msg=single(&src,out,&cfg,pw,j)?;if s.split>0{msg+=&split_file(out,s.split,j)?}return Ok(msg)}
 // 1차 후보를 보존하고 다음 후보를 검증한 후에만 교체합니다.
 let folder=tempfile::Builder::new().prefix(".ongi-candidates-").tempdir_in(parent(out))?;
 let mut options=vec![(3,4,16),(5,s.dict,s.block)];
 if cfg.level==6{options.push((if k=="zip"{6}else{4},8,64));if k=="7z"{options.push((5,32,128))}}
 if total>256<<20{options.truncate(2);}
 if free_bytes(parent(out))?<total.saturating_mul(2).saturating_add(16<<20){options.truncate(1);}if total>2u64<<30{options=vec![(5,s.dict,s.block)];}
 if k=="zip"&&total>32<<20{options.retain(|x|x.0!=6)}
 let mut best=None;let mut log=vec![];let started=Instant::now();
 for (i,(level,dict,block)) in options.iter().enumerate(){
 checkpoint(j)?;if i>0&&started.elapsed()>Duration::from_secs(120){break}
 let mut opt=cfg.clone();opt.alg=if k=="7z"&&i==2{2}else if k=="7z"&&i==3{1}else{0};opt.level=*level;opt.dict=*dict;opt.block=*block;opt.verify=true;opt.verify_mb=0;opt.split=0;
 let p=folder.path().join(format!("candidate{i}.{k}"));
 j.lock().unwrap().detail=format!("후보 {} / {} · {}",i+1,options.len(),LEVELS[*level]);
 single(&src,&p,&opt,pw,j)?;let bytes=p.metadata()?.len();
 log.push(format!("{} {} {} B",if k=="7z"{["LZMA2","LZMA","PPMd"][opt.alg]}else if *level==6{"Zopfli"}else{"Deflate"},LEVELS[*level],bytes));
 if best.as_ref().is_none_or(|(b,_):&(u64,PathBuf)|bytes<*b){
  if let Some((_,old))=best.take(){fs::remove_file(old)?;}
  best=Some((bytes,p));
 }else{fs::remove_file(p)?;}
 }
 checkpoint(j)?;let (bytes,p)=best.context("유효한 후보가 없습니다")?;if let Err(link)=fs::hard_link(&p,out){
 ensure!(!out.exists(),"같은 이름의 파일이 이미 있습니다");
 let mut t=NamedTempFile::new_in(parent(out))?;stage(j,"결과 저장",bytes,1);
 ensure!(io::copy(&mut Meter(File::open(&p)?,j),&mut t)?==bytes,"결과 복사 실패 · {link}");t.as_file().sync_all()?;checkpoint(j)?;t.persist_noclobber(out)?;
 }
 let split=if s.split>0{split_file(out,s.split,j)?}else{String::new()};
 Ok(format!("{} → {} · 절감 {}\n검사한 후보   {}\n{}{}",human(total),human(bytes),ratio(total,bytes),log.join("  /  "),out.display(),split))
}

pub fn rewrite(list:&List,out:&Path,remove:&BTreeSet<String>,rename:Option<(&str,&str)>,extra:&[PathBuf],note:&str,s:&Settings,j:&Job)->Result<String>{
 ensure!(kind(&list.path)=="zip"&&kind(out)=="zip"&&!out.exists(),"새 ZIP 이름을 선택하세요");ensure!(list.items.iter().all(|x|x.attr!="암호화"),"암호 ZIP 편집은 지원하지 않습니다");
 let add=if extra.is_empty(){vec![]}else{gather(extra,j)?};let mut tmp=tempfile::Builder::new().suffix(".zip").tempfile_in(parent(out))?;
 let mut a=zip::ZipArchive::new(File::open(&list.path)?)?;
 stage(j,"ZIP 사본 편집",list.total,list.items.len()+add.len());
 let mut w=zip::ZipWriter::new(tmp.as_file_mut());w.set_comment(note.to_string());
 for(i,it)in list.items.iter().enumerate(){checkpoint(j)?;if !remove.is_empty()&&wanted(it,remove){continue}
 let mut name=it.name.clone();if let Some((old,new))=rename{if name==old||name.starts_with(&format!("{old}/")){name=clean(&format!("{}{}",new,&name[old.len()..]))?;}}
 if it.dir{name.push('/');}
 let file=a.by_index_raw(i)?;w.raw_copy_file_rename(file,name)?;advance(j,it.size as usize);j.lock().unwrap().n+=1;}
 zip_add(&mut w,&add,s,"",j)?;w.finish()?.flush()?;let l=scan(tmp.path(),s,"",j)?;verify(&l,s,"",j)?;checkpoint(j)?;tmp.persist_noclobber(out)?;Ok(format!("원본 보존 · 새 사본 저장\n{}",out.display()))
}

pub fn free_bytes(p:&Path)->Result<u64>{
 use std::os::windows::ffi::OsStrExt;
 #[link(name="kernel32")]extern "system"{fn GetDiskFreeSpaceExW(p:*const u16,available:*mut u64,total:*mut u64,free:*mut u64)->i32;}
 let name:Vec<_>=p.as_os_str().encode_wide().chain(Some(0)).collect();let mut avail=0;
 if unsafe{GetDiskFreeSpaceExW(name.as_ptr(),&mut avail,std::ptr::null_mut(),std::ptr::null_mut())}==0{return Err(io::Error::last_os_error().into())}
 Ok(avail)
}

#[cfg(test)] #[path="engine_tests.rs"] mod tests;
