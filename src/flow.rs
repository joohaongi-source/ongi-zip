//! 우클릭·즉시 실행 흐름. 압축 엔진은 바꾸지 않고, 실행 전 준비와 실패 안내만 담당한다.
use crate::engine::*;
use anyhow::{Result,anyhow,ensure};
use std::{collections::BTreeSet,fs,io,path::{Path,PathBuf},thread::sleep,time::{Duration,Instant}};

/// 여러 항목을 받아 압축하는 명령. 나머지 명령은 압축파일을 대상으로 한다.
pub const PACK:[&str;6]=["--new","--setup","--zip","--quick","--7z","--each"];
/// 추가 옵션 메뉴가 파일마다 프로그램을 따로 실행하는 명령 (shell.rs의 FLAGS). 새 하위 메뉴의 나머지 명령은
/// 고른 항목을 한 번에 넘기므로 기다리지 않는다.
const APART:[&str;3]=["--new","--quick","--each"];
/// 작은 작업창에서 하는 일.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Work{Pack,Unpack,Test}
/// 우클릭 작업이면 작은 작업창으로 띄운다. 압축 설정 창과 열기는 큰 화면을 쓴다.
pub fn small(flag:&str,s:&Settings)->Option<Work>{match flag{
 "--zip"|"--quick"|"--7z"|"--each"=>Some(Work::Pack),
 "--new" if s.quick_zip=>Some(Work::Pack),
 "--here"|"--auto"|"--named"|"--choose"=>Some(Work::Unpack),
 "--test"=>Some(Work::Test),_=>None}}
/// 따로 실행된 프로그램을 기다리는 시간. 새 항목이 오면 다시 센다.
const QUIET:Duration=Duration::from_millis(600);

/// 이미 쉬운 말로 풀어 쓴 안내문.
#[derive(Debug)]
struct Told(String);
impl std::fmt::Display for Told{fn fmt(&self,f:&mut std::fmt::Formatter)->std::fmt::Result{f.write_str(&self.0)}}
impl std::error::Error for Told{}

/// 실행 인수를 명령과 경로로 나눈다. 다른 프로그램이 대신 처리하면 Err(())로 알려 바로 끝낸다.
pub fn launch(args:Vec<std::ffi::OsString>)->std::result::Result<Option<(String,Vec<PathBuf>)>,()>{
 let Some(first)=args.first().and_then(|a|a.to_str().map(str::to_owned)).or_else(||args.first().map(|_|String::new())) else {return Ok(None)};
 if first=="--screenshot"{return Ok(None)}
 let flag=if first.starts_with("--"){first}else{String::new()};
 let paths:Vec<PathBuf>=args.into_iter().skip(usize::from(!flag.is_empty())).map(PathBuf::from).collect();
 if paths.is_empty(){return Ok(None)}
 // 추가 옵션 메뉴는 고른 파일마다 프로그램을 따로 실행하므로 여기서 한 묶음으로 모은다.
 if paths.len()>1||!APART.contains(&flag.as_str()){return Ok(Some((flag,paths)))}
 match collect(&parent(&settings_file()).join("queue"),&flag,&paths,QUIET){Some(v)=>Ok(Some((flag,v))),None=>Err(())}
}
/// 거의 동시에 실행된 프로그램들의 경로를 모은다. 다른 프로그램이 내 경로를 가져갔으면 None.
/// 모으지 못해도 요청을 잃지 않도록 내 경로만이라도 돌려준다.
pub fn collect(root:&Path,flag:&str,paths:&[PathBuf],quiet:Duration)->Option<Vec<PathBuf>>{
 let dir=root.join(flag.trim_start_matches('-'));
 let mine=match enqueue(&dir,paths){Ok(p)=>p,Err(_)=>return Some(paths.to_vec())};
 let start=Instant::now();
 while mine.exists(){
  // 독점으로 연 파일은 프로그램이 비정상 종료해도 Windows가 풀어 준다.
  if let Ok(_lock)=lock(&dir){
   if !mine.exists(){return None}
   let (mut count,mut since)=(0,Instant::now());
   while since.elapsed()<quiet{
    let n=waiting(&dir).len();if n!=count{count=n;since=Instant::now();}
    sleep(Duration::from_millis(20));
   }
   let mut all=paths.to_vec();
   for p in waiting(&dir){
    // 중단된 이전 실행의 오래된 요청은 되살리지 않는다.
    let old=fs::metadata(&p).and_then(|m|m.modified()).ok().and_then(|t|t.elapsed().ok()).is_some_and(|t|t>Duration::from_secs(60));
    let list=fs::read(&p).ok().and_then(|b|serde_json::from_slice::<Vec<PathBuf>>(&b).ok());
    if fs::remove_file(&p).is_ok()&&!old{all.extend(list.unwrap_or_default());}
   }
   all.sort();all.dedup();return Some(all)
  }
  if start.elapsed()>Duration::from_secs(30){return fs::remove_file(&mine).is_ok().then(||paths.to_vec())}
  sleep(Duration::from_millis(20));
 }
 None
}
fn enqueue(dir:&Path,paths:&[PathBuf])->Result<PathBuf>{
 fs::create_dir_all(dir)?;
 let mut t=tempfile::Builder::new().suffix(".tmp").tempfile_in(dir)?;
 serde_json::to_writer(&mut t,paths)?;
 let p=t.path().with_extension("job");t.persist_noclobber(&p)?;Ok(p)
}
fn lock(dir:&Path)->io::Result<fs::File>{
 use std::os::windows::fs::OpenOptionsExt;
 fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(dir.join("lock"))
}
fn waiting(dir:&Path)->Vec<PathBuf>{
 fs::read_dir(dir).into_iter().flatten().flatten().map(|f|f.path()).filter(|p|p.extension().is_some_and(|e|e=="job")).collect()
}

/// 이미 있는 이름이면 확장자 앞에 번호를 붙인다. tar.gz 같은 이중 확장자도 유지한다.
pub fn free_path(p:&Path)->PathBuf{
 let k=kind(p);if k.is_empty(){return unique(p)}
 numbered(parent(p),&stem(p),&k)
}
fn numbered(dir:&Path,base:&str,k:&str)->PathBuf{
 let first=dir.join(format!("{base}.{k}"));if !first.exists(){return first}
 (2..1_000_000).map(|n|dir.join(format!("{base} ({n}).{k}"))).find(|p|!p.exists()).unwrap_or(first)
}
/// 풀 곳. root는 맨 위 폴더에 붙일 새 이름, found는 다 풀고 나서 보여 줄 결과다.
#[derive(Clone,Debug,Default)]
pub struct Spot{pub out:PathBuf,pub root:Option<String>,pub found:Vec<PathBuf>}
/// 이미 있는 폴더면 이름 끝에 번호를 붙인다. 폴더 이름의 점은 확장자가 아니므로 그대로 둔다.
pub fn free_folder(p:&Path)->PathBuf{
 if !p.exists(){return p.into()}let name=leaf(p);
 (2..1_000_000).map(|n|parent(p).join(format!("{name} ({n})"))).find(|p|!p.exists()).unwrap_or(p.into())
}
/// 어디에 풀지 정한다. 이름이 같으면 '둘 다 보관'일 때는 있던 폴더에 섞지 않고 "(2)" 폴더를 만든다.
/// 건너뛰기나 덮어쓰기를 고른 사람은 있던 폴더에 이어서 풀려는 것이므로 그 폴더를 그대로 쓴다.
pub fn spot(l:&List,sel:&BTreeSet<String>,base:&Path,mode:usize,s:&Settings)->Spot{
 let both=s.collision==0;let out=destination(l,base,mode);
 if out!=base{let out=if both{free_folder(&out)}else{out};return Spot{found:vec![out.clone()],out,root:None}}
 let mut tops=std::collections::BTreeMap::<&str,bool>::new();
 for it in l.items.iter().filter(|x|wanted(x,sel)){let (top,dir)=it.name.split_once('/').map_or((it.name.as_str(),it.dir),|x|(x.0,true));*tops.entry(top).or_default()|=dir;}
 if let (Some((name,true)),1)=(tops.first_key_value(),tops.len()){let p=base.join(name);
  if both&&sel.is_empty()&&p.exists(){let q=free_folder(&p);return Spot{out,root:Some(leaf(&q)),found:vec![q]}}}
 let found=tops.into_iter().map(|(n,dir)|{let p=base.join(n);if both&&!dir{unique(&p)}else{p}}).collect();
 Spot{out,root:None,found}
}
/// 결과를 보려면 열 폴더. 폴더 하나면 그 안, 아니면 결과가 놓인 폴더다.
pub fn home(found:&[PathBuf],out:&Path)->PathBuf{match found{
 [one] if one.is_dir()=>one.clone(),[one,..] if parent(one).is_dir()=>parent(one).into(),_=>out.into()}}
/// 긴 경로는 찾는 데 필요한 뒤쪽을 남긴다.
pub fn tail(p:&Path,most:usize)->String{
 let t=p.display().to_string();let t=t.strip_prefix(r"\\?\").unwrap_or(&t).to_owned();let n=t.chars().count();
 if n<=most{t}else{format!("…{}",t.chars().skip(n-most).collect::<String>())}
}
/// GZ처럼 파일 하나만 담는 형식으로는 묶음을 만들 수 없어 ZIP을 쓴다.
pub fn holds(paths:&[PathBuf],k:&str)->String{
 let one=paths.len()==1&&paths[0].is_file();
 if matches!(k,"gz"|"bz2"|"xz"|"zst")&&!one{"zip".into()}else{k.into()}
}
/// 결과 이름: 파일 하나는 확장자를 뺀 이름, 폴더 하나는 폴더 이름, 여러 개는 들어 있는 폴더 이름.
pub fn target(paths:&[PathBuf],k:&str)->Result<PathBuf>{
 let first=paths.first().ok_or_else(||anyhow!("압축할 파일을 선택하세요."))?;
 ensure!(first.file_name().is_some(),"드라이브 전체를 바로 압축할 수 없습니다.");
 let base=if paths.len()>1{let n=leaf(parent(first));if n.is_empty(){"새 압축파일".into()}else{n}}
 else if first.is_dir(){leaf(first)}else{first.file_stem().unwrap_or_default().to_string_lossy().into_owned()};
 Ok(numbered(parent(first),&base,k))
}
/// 항목마다 압축파일을 하나씩 만든다. 하나가 실패해도 나머지는 계속한다.
pub fn pack_each(paths:&[PathBuf],k:&str,s:&Settings,j:&Job)->Result<PathBuf>{
 let mut last=PathBuf::new();let mut bad=vec![];
 for p in paths{
  let r=(||{ensure!(p.file_name().is_some(),"드라이브 전체를 바로 압축할 수 없습니다.");
   let k=holds(std::slice::from_ref(p),k);let out=numbered(parent(p),&leaf(p),&k);
   create(std::slice::from_ref(p),&out,s,"",j)?;Ok(out)})();
  match r{Ok(out)=>last=out,Err(e)if cancelled(&e)=>return Err(e),Err(e)=>bad.push((leaf(p),e))}
 }
 partial(paths.len(),bad)?;Ok(last)
}
/// 여러 개 중 일부가 실패했을 때 파일별 이유를 모아 알린다.
pub fn partial(total:usize,bad:Vec<(String,anyhow::Error)>)->Result<()>{
 if bad.is_empty(){return Ok(())}
 if total==1{return Err(bad.into_iter().next().unwrap().1)}
 let mut text=format!("{total}개 중 {}개를 마치지 못했습니다. 나머지는 정상 처리했습니다.",bad.len());
 for (name,e) in &bad{let (why,fix)=reason(e);text+=&format!("\n\n{name}\n원인: {why}\n해결 방법: {fix}");}
 Err(Told(text).into())
}

/// 실제로 풀릴 항목 중 보안 설정의 경고 확장자를 가진 파일.
pub fn risky(l:&List,sel:&BTreeSet<String>,s:&Settings)->Vec<String>{
 l.items.iter().filter(|x|!x.dir&&wanted(x,sel)&&matches_ext(&x.name,&s.warn)&&!matches_ext(&x.name,&s.exclude)).map(|x|x.name.clone()).collect()
}
pub fn space(need:u64,free:u64)->Result<()>{
 ensure!(need<=free,"저장 공간이 부족합니다 · 필요 {} · 남음 {}",human(need),human(free));Ok(())
}
/// 풀기 전에 남은 공간을 확인한다. 공간을 읽지 못하면 막지 않고 진행한다.
pub fn room(l:&List,sel:&BTreeSet<String>,out:&Path)->Result<()>{
 let need=l.items.iter().filter(|x|wanted(x,sel)).map(|x|x.size).sum();
 match out.ancestors().find(|p|p.is_dir()).map(free_bytes){Some(Ok(free))=>space(need,free),_=>Ok(())}
}

pub fn cancelled(e:&anyhow::Error)->bool{format!("{e:#}").contains("작업이 취소되었습니다")}
fn os_code(text:&str)->Option<u32>{text.rsplit_once("(os error ")?.1.split(')').next()?.parse().ok()}
/// 암호가 없거나 틀려서 실패했는지. tried는 암호를 넣어 본 경우다.
pub fn needs_password(e:&anyhow::Error,encrypted:bool,tried:bool)->bool{
 use sevenz_rust2::Error as Seven;use zip::result::ZipError;
 e.chain().any(|c|matches!(c.downcast_ref::<Seven>(),Some(Seven::PasswordRequired|Seven::MaybeBadPassword(_)))
  ||matches!(c.downcast_ref::<ZipError>(),Some(ZipError::InvalidPassword)))
 ||tried&&encrypted&&!cancelled(e)&&os_code(&format!("{e:#}")).is_none()&&damaged(&format!("{e:#}").to_lowercase())
}
fn damaged(t:&str)->bool{
 ["checksum","crc","corrupt","invalid","unexpected end","failed to fill","크기 불일치","누락","헤더 오류","잘렸","eocd","could not find"].iter().any(|w|t.contains(w))
}
fn reason(e:&anyhow::Error)->(String,String){
 let text=format!("{e:#}");let t=text.to_lowercase();let is=|v:&[&str]|v.iter().any(|w|t.contains(w));
 let pair=|a:&str,b:&str|(a.to_owned(),b.to_owned());
 match os_code(&text){
  Some(112|39)=>return pair("저장 공간이 부족합니다.","필요 없는 파일을 지우거나 공간이 넉넉한 드라이브에 저장하세요."),
  Some(5|19)=>return pair("이 폴더나 파일을 쓸 권한이 없습니다.","바탕 화면이나 문서처럼 내가 쓸 수 있는 폴더에서 다시 시도하세요."),
  Some(32|33)=>return pair("다른 프로그램에서 사용 중인 파일입니다.","그 파일을 연 프로그램을 닫고 다시 시도하세요."),
  Some(2|3|15|21|53)=>return pair("파일이나 저장 위치를 찾을 수 없습니다.","파일이 옮겨졌는지, 드라이브가 연결돼 있는지 확인하세요."),
  _=>()}
 if is(&["저장 공간이 부족"]){return (text.lines().next().unwrap_or_default().into(),"필요 없는 파일을 지우거나 공간이 넉넉한 드라이브에 저장하세요.".into())}
 if is(&["용량 제한","용량 한도"]){return pair("압축을 푼 크기가 설정한 제한보다 큽니다.","믿을 수 있는 파일이면 환경설정(F5) → 보안 설정에서 해제 용량 제한을 늘리세요.")}
 if needs_password(e,false,false)||is(&["password required","provided password"]){return pair("암호가 필요하거나 입력한 암호가 맞지 않습니다.","압축파일을 하나만 열어 암호를 정확히 입력하세요. 대소문자와 한/영 상태도 확인하세요.")}
 if is(&["대상 이름 중복","결과 이름 충돌"]){return pair("한 묶음 안에 같은 이름이 있습니다.","이름을 바꾸거나 각각 압축을 사용하세요. 풀 때는 빈 폴더에 풀어 보세요.")}
 if is(&["나눠진 rar"]){return (text.lines().next().unwrap_or_default().into(),"나눠진 조각을 모두 같은 폴더에 두고 이름을 바꾸지 마세요. 그다음 첫 번째 조각을 여세요.".into())}
 if is(&["메모리가 모자"]){return pair("이 압축파일을 풀 메모리가 모자랍니다.","다른 프로그램을 닫고 다시 시도하세요.")}
 if is(&["링크","연결 또는 잘못된 폴더","위험하거나 지원하지 않는 경로"]){return pair("보호를 위해 막은 폴더 연결이나 위험한 파일 이름이 있습니다.","일반 폴더에 저장하고, 압축파일의 출처를 확인하세요.")}
 if is(&["미지원","지원하지 않는","unsupported"]){return pair("지원하지 않는 압축 방식입니다.","파일을 만든 프로그램으로 풀거나 ZIP으로 다시 받아 주세요.")}
 if damaged(&t){return pair("압축파일이 손상됐거나 끝까지 받지 못했습니다.","파일을 다시 내려받거나 보낸 사람에게 다시 요청하세요.")}
 pair("작업 중 문제가 생겼습니다.","아래 자세한 내용을 확인하고 다시 시도하세요. 원본은 그대로 있습니다.")
}
/// 오류를 원인과 해결 방법으로 바꾼다. 자세한 내용은 문의용으로 남긴다.
pub fn explain(e:&anyhow::Error)->String{
 if let Some(t)=e.downcast_ref::<Told>(){return t.0.clone()}
 let (why,fix)=reason(e);
 format!("작업을 마치지 못했습니다.\n\n원인: {why}\n해결 방법: {fix}\n\n자세한 내용: {e:#}")
}
