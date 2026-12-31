//! 압축파일 안의 문서와 사진을 임시 폴더에 풀어 기본 프로그램으로 엽니다.
//! 바로 여는 형식만 허용 목록에 두고, 실행 파일과 스크립트를 포함한 나머지는 열지 않습니다.
//! 푼 파일은 읽기 전용으로 두며, 정리할 때도 읽기 전용인 파일만 지워 사용자가 저장한 파일을 보호합니다.
use crate::engine::*;
use anyhow::{Result,Context,ensure};
use std::{fs::{self,File},io,path::{Path,PathBuf},time::{Duration,SystemTime},os::windows::{ffi::OsStrExt,fs::OpenOptionsExt}};

// 매크로 문서(docm 등), 웹 문서(html, svg)는 스크립트를 담을 수 있어 넣지 않는다.
const SAFE:&str="txt log md csv tsv json ini pdf rtf doc docx xls xlsx ppt pptx hwp hwpx odt ods odp epub \
 jpg jpeg jfif png gif bmp webp heic heif tif tiff ico avif mp3 wav flac ogg m4a aac mp4 m4v mov mkv avi webm";
// 방금 연 파일은 프로그램이 아직 읽는 중일 수 있어 바로 지우지 않는다.
pub const RECENT:Duration=Duration::from_secs(60);
const DIR:&str="open-";
const WORK:&str="work-";
const DRAG:&str="drag-";

/// 바로 열지 않을 파일이면 사용자에게 보여 줄 이유를 돌려준다.
pub fn refuse(name:&str,s:&Settings)->Option<String>{
 let file=leaf(Path::new(name));
 let why=if matches_ext(name,RISK){"실행 파일이나 스크립트일 수 있어 자동으로 열지 않습니다."}
 else if matches_ext(name,&s.warn){"환경설정의 ‘경고할 확장자’에 있는 형식이라 자동으로 열지 않습니다."}
 else if !matches_ext(name,SAFE){"바로 열 수 있는 문서·사진 형식이 아닙니다."}
 else{return None};
 Some(format!("{file}\n{why}\n믿을 수 있는 파일이면 ‘선택 풀기’로 꺼낸 뒤 직접 여세요."))
}
pub fn home()->PathBuf{std::env::temp_dir().join("ONGI ZIP")}

/// 창 하나가 연 임시 파일 묶음. 잠금 파일을 쥐고 있는 동안 다른 창이 정리하지 않는다.
pub struct Shelf{dir:PathBuf,lock:Option<File>}
impl Shelf{
 pub fn create(home:&Path)->Result<Self>{
  fs::create_dir_all(home).context("임시 폴더를 만들 수 없습니다")?;
  let id=SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?.as_nanos();
  let dir=home.join(format!("{DIR}{}-{id}",std::process::id()));
  let lock=File::options().write(true).create_new(true).share_mode(0).open(lock_of(&dir))?;
  fs::create_dir(&dir)?;Ok(Self{dir,lock:Some(lock)})
 }
 /// 끌어서 풀 파일을 둘 새 폴더. 받은 프로그램이 늦게 읽을 수 있어 오래된 것만 먼저 치운다.
 pub fn parcel(&self)->Result<PathBuf>{
  for d in folders(&self.dir){if leaf(&d).starts_with(DRAG){expire(&d,RECENT);}}
  Ok(tempfile::Builder::new().prefix(DRAG).tempdir_in(&self.dir)?.keep())
 }
 pub fn open(&self,list:&List,name:&str,s:&Settings,pw:&str,j:&Job,launch:impl FnOnce(&Path)->Result<()>)->Result<()>{
  if let Some(why)=refuse(name,s){anyhow::bail!(why)}
  let it=list.items.iter().find(|x|x.name==name&&!x.dir).context("파일을 찾을 수 없습니다")?;
  ensure!(it.attr!="암호화"||!pw.is_empty(),"암호가 걸린 파일입니다. ‘선택 풀기’에서 암호를 입력해 꺼낸 뒤 여세요.");
  let mut opt=s.clone();opt.exclude.clear();
  // 다른 항목이 섞이지 않게 고른 파일 하나만 풀고, 새 빈 폴더로 옮겨서 연다.
  let work=tempfile::Builder::new().prefix(WORK).tempdir_in(&self.dir)?;
  extract(list,work.path(),&[name.to_owned()].into(),&opt,pw,j)?;
  let spot=tempfile::Builder::new().prefix("file-").tempdir_in(&self.dir)?;
  let file=spot.path().join(leaf(Path::new(name)));
  fs::rename(work.path().join(clean(name)?),&file)?;
  checkpoint(j)?;stage(j,"기본 프로그램으로 여는 중",0,1);
  read_only(&file,true)?;let _=spot.keep();
  launch(&file)
 }
}
impl Drop for Shelf{fn drop(&mut self){self.lock.take();tidy(&self.dir,RECENT);}}
/// 끌어서 푼 폴더는 다른 임시 파일보다 열 배 오래 둔다.
fn expire(d:&Path,keep:Duration){
 let old=fs::metadata(d).and_then(|m|m.modified()).ok().and_then(|t|t.elapsed().ok()).is_none_or(|t|t>=keep*10);
 if old{let _=fs::remove_dir_all(d);}
}
fn lock_of(dir:&Path)->PathBuf{dir.with_extension("lock")}
fn read_only(p:&Path,on:bool)->io::Result<()>{let mut m=fs::metadata(p)?.permissions();m.set_readonly(on);fs::set_permissions(p,m)}
fn folders(p:&Path)->Vec<PathBuf>{fs::read_dir(p).into_iter().flatten().flatten().filter(|e|e.file_type().is_ok_and(|t|t.is_dir())).map(|e|e.path()).collect()}

/// 이미 닫힌 창이 남긴 임시 파일을 정리한다. 사용 중인 파일은 다음 시작 때 다시 시도한다.
pub fn sweep(home:&Path,keep:Duration){for d in folders(home){if leaf(&d).starts_with(DIR){tidy(&d,keep)}}}
fn tidy(dir:&Path,keep:Duration){
 // 잠금 파일을 지울 수 없으면 그 창이 아직 열려 있다.
 if fs::remove_file(lock_of(dir)).is_err_and(|e|e.kind()!=io::ErrorKind::NotFound){return}
 for d in folders(dir){
  if leaf(&d).starts_with(WORK){let _=fs::remove_dir_all(&d);continue}
  if leaf(&d).starts_with(DRAG){expire(&d,keep);continue}
  for e in fs::read_dir(&d).into_iter().flatten().flatten(){
   let Ok(m)=e.metadata()else{continue};let p=e.path();
   let fresh=m.modified().ok().and_then(|t|t.elapsed().ok()).is_some_and(|t|t<keep);
   if !m.is_file()||!m.permissions().readonly()||fresh{continue}
   if read_only(&p,false).is_ok()&&fs::remove_file(&p).is_err(){let _=read_only(&p,true);}
  }
  let _=fs::remove_dir(&d);
 }
 let _=fs::remove_dir(dir);
}

/// 탐색기에서 더블클릭한 것과 같은 방식으로 기본 프로그램을 실행한다. 작업 스레드에서 호출한다.
pub fn launch(file:&Path)->Result<()>{
 use windows_sys::Win32::{UI::Shell::*,UI::WindowsAndMessaging::SW_SHOWNORMAL,System::Com::*,Foundation::ERROR_NO_ASSOCIATION};
 let wide=|s:&std::ffi::OsStr|s.encode_wide().chain(Some(0)).collect::<Vec<u16>>();
 let path=wide(file.as_os_str());let cwd=wide(home().as_os_str());let choose=wide("openas".as_ref());
 let run=|verb:*const u16|->io::Result<()>{
  let mut i:SHELLEXECUTEINFOW=unsafe{std::mem::zeroed()};
  i.cbSize=std::mem::size_of::<SHELLEXECUTEINFOW>()as u32;i.fMask=SEE_MASK_NOASYNC|SEE_MASK_FLAG_NO_UI;
  i.lpVerb=verb;i.lpFile=path.as_ptr();i.lpDirectory=cwd.as_ptr();i.nShow=SW_SHOWNORMAL;
  if unsafe{ShellExecuteExW(&mut i)}==0{Err(io::Error::last_os_error())}else{Ok(())}
 };
 let com=unsafe{CoInitializeEx(std::ptr::null(),(COINIT_APARTMENTTHREADED|COINIT_DISABLE_OLE1DDE)as u32)};
 let mut r=run(std::ptr::null());
 // 연결된 프로그램이 없으면 Windows의 ‘연결 프로그램 선택’ 창을 띄운다.
 if r.as_ref().is_err_and(|e|e.raw_os_error()==Some(ERROR_NO_ASSOCIATION as i32)){r=run(choose.as_ptr());}
 if com>=0{unsafe{CoUninitialize()}}
 match r{Err(e)if e.raw_os_error()==Some(1223)=>Ok(()),r=>r.context("기본 프로그램으로 열 수 없습니다. ‘선택 풀기’로 꺼낸 뒤 여세요.")}
}

#[cfg(test)]
mod tests{
 use super::*;
 use std::{io::Write,cell::RefCell};
 // (이름, 내용)으로 시험용 ZIP을 만든다.
 fn archive(dir:&Path,items:&[(&str,&[u8])])->List{
  let p=dir.join("시험.zip");let mut z=zip::ZipWriter::new(File::create(&p).unwrap());
  for (n,b) in items{z.start_file(*n,zip::write::SimpleFileOptions::default()).unwrap();z.write_all(b).unwrap();}
  z.finish().unwrap();scan(&p,&Settings::default(),"",&job()).unwrap()
 }
 fn opened(shelf:&Shelf,l:&List,name:&str,s:&Settings)->Result<PathBuf>{
  let got=RefCell::new(None);
  shelf.open(l,name,s,"",&job(),|p|{*got.borrow_mut()=Some(p.to_path_buf());Ok(())})?;
  got.into_inner().context("실행되지 않음")
 }
 fn files(p:&Path)->Vec<PathBuf>{walkdir::WalkDir::new(p).into_iter().flatten().filter(|e|e.file_type().is_file()&&!e.file_name().to_string_lossy().ends_with(".lock")).map(|e|e.into_path()).collect()}
 fn age(p:&Path){let ro=|v|{let mut m=fs::metadata(p).unwrap().permissions();m.set_readonly(v);fs::set_permissions(p,m).unwrap()};ro(false);File::options().write(true).open(p).unwrap().set_modified(std::time::SystemTime::now()-Duration::from_secs(3600)).unwrap();ro(true);}

 #[test]fn documents_and_photos_are_allowed(){
  let s=Settings::default();
  for n in ["보고서.hwp","a/b/계약서.PDF","표.xlsx","메모.txt","사진.JPG","그림.png","휴대폰.heic"]{assert_eq!(refuse(n,&s),None,"{n}");}
 }
 #[test]fn programs_and_scripts_are_refused(){
  let s=Settings::default();
  for n in RISK.split(' ').chain(["msix","appref-ms","ps1xml","vbe","jse","sct","docm","xlsm","html","svg","py","library-ms","search-ms","settingcontent-ms","rdp","one"]){assert!(refuse(&format!("폴더/파일.{n}"),&s).is_some(),"{n}");}
  for n in ["사진.jpg.exe","사진.jpg.LNK","확장자없음",".txt","폴더.txt/실행.bat"]{assert!(refuse(n,&s).is_some(),"{n}");}
 }
 #[test]fn users_own_warning_list_is_respected(){
  let s=Settings{warn:"exe pdf".into(),..Default::default()};
  assert!(refuse("문서.pdf",&s).is_some());assert!(refuse("문서.txt",&s).is_none());
 }
 #[test]fn only_the_chosen_file_is_extracted_and_launched(){
  let t=tempfile::tempdir().unwrap();let l=archive(t.path(),&[("자료/메모.txt",b"hello"),("자료/version.dll",b"MZ"),("메모.txt",b"other")]);
  let home=t.path().join("열기");let shelf=Shelf::create(&home).unwrap();
  let p=opened(&shelf,&l,"자료/메모.txt",&Settings::default()).unwrap();
  assert_eq!(fs::read(&p).unwrap(),b"hello");assert_eq!(leaf(&p),"메모.txt");
  assert_eq!(files(&home),vec![p.clone()]);
  assert!(fs::metadata(&p).unwrap().permissions().readonly());
 }
 #[test]fn item_named_like_its_folder_opens(){
  let t=tempfile::tempdir().unwrap();let l=archive(t.path(),&[("a.txt/a.txt",b"x")]);
  let shelf=Shelf::create(&t.path().join("h")).unwrap();
  assert_eq!(fs::read(opened(&shelf,&l,"a.txt/a.txt",&Settings::default()).unwrap()).unwrap(),b"x");
 }
 #[test]fn exclude_setting_does_not_block_opening(){
  let t=tempfile::tempdir().unwrap();let l=archive(t.path(),&[("a.txt",b"x")]);
  let shelf=Shelf::create(&t.path().join("h")).unwrap();
  opened(&shelf,&l,"a.txt",&Settings{exclude:"txt".into(),..Default::default()}).unwrap();
 }
 #[test]fn refused_file_is_never_extracted_even_if_asked_directly(){
  let t=tempfile::tempdir().unwrap();let l=archive(t.path(),&[("a.bat",b"x")]);
  let home=t.path().join("h");let shelf=Shelf::create(&home).unwrap();
  assert!(opened(&shelf,&l,"a.bat",&Settings::default()).is_err());assert!(files(&home).is_empty());
 }
 #[test]fn size_limit_still_applies(){
  let t=tempfile::tempdir().unwrap();let l=archive(t.path(),&[("a.txt",b"x")]);
  let home=t.path().join("h");let shelf=Shelf::create(&home).unwrap();
  assert!(opened(&shelf,&l,"a.txt",&Settings{limit:0,..Default::default()}).is_err());assert!(files(&home).is_empty());
 }
 #[test]fn cancelled_job_does_not_launch(){
  let t=tempfile::tempdir().unwrap();let l=archive(t.path(),&[("a.txt",b"x")]);
  let home=t.path().join("h");let shelf=Shelf::create(&home).unwrap();let j=job();j.lock().unwrap().cancel=true;
  assert!(shelf.open(&l,"a.txt",&Settings::default(),"",&j,|_|panic!("실행됨")).is_err());assert!(files(&home).is_empty());
 }
 #[test]fn locked_zip_explains_where_to_type_password(){
  let t=tempfile::tempdir().unwrap();let src=t.path().join("a.txt");fs::write(&src,b"x").unwrap();let p=t.path().join("암호.zip");
  let s=Settings::default();create(&[src],&p,&s,"pw",&job()).unwrap();let l=scan(&p,&s,"",&job()).unwrap();
  let shelf=Shelf::create(&t.path().join("h")).unwrap();
  let e=opened(&shelf,&l,"a.txt",&s).unwrap_err().to_string();assert!(e.contains("선택 풀기"),"{e}");
  shelf.open(&l,"a.txt",&s,"pw",&job(),|p|{assert_eq!(fs::read(p)?,b"x");Ok(())}).unwrap();
 }
 #[test]fn closing_removes_older_files_and_folders(){
  let t=tempfile::tempdir().unwrap();let l=archive(t.path(),&[("a.txt",b"x")]);
  let home=t.path().join("h");let shelf=Shelf::create(&home).unwrap();
  age(&opened(&shelf,&l,"a.txt",&Settings::default()).unwrap());drop(shelf);
  assert_eq!(fs::read_dir(&home).unwrap().count(),0);
 }
 #[test]fn just_opened_file_survives_closing_until_next_start(){
  let t=tempfile::tempdir().unwrap();let l=archive(t.path(),&[("a.txt",b"x")]);
  let home=t.path().join("h");let shelf=Shelf::create(&home).unwrap();
  let p=opened(&shelf,&l,"a.txt",&Settings::default()).unwrap();drop(shelf);assert!(p.exists());
  sweep(&home,Duration::ZERO);assert_eq!(fs::read_dir(&home).unwrap().count(),0);
 }
 #[test]fn another_running_window_is_left_alone(){
  let t=tempfile::tempdir().unwrap();let l=archive(t.path(),&[("a.txt",b"x")]);
  let home=t.path().join("h");let shelf=Shelf::create(&home).unwrap();
  let p=opened(&shelf,&l,"a.txt",&Settings::default()).unwrap();
  sweep(&home,Duration::ZERO);assert!(p.exists());
 }
 #[test]fn files_the_user_saved_or_edited_are_kept(){
  let t=tempfile::tempdir().unwrap();let l=archive(t.path(),&[("a.txt",b"x"),("b.txt",b"x")]);
  let home=t.path().join("h");let shelf=Shelf::create(&home).unwrap();let s=Settings::default();
  let a=opened(&shelf,&l,"a.txt",&s).unwrap();let mine=parent(&a).join("내가 저장.txt");fs::write(&mine,b"mine").unwrap();
  let b=opened(&shelf,&l,"b.txt",&s).unwrap();read_only(&b,false).unwrap();
  fs::write(&b,b"edited").unwrap();drop(shelf);
  sweep(&home,Duration::ZERO);
  assert!(!a.exists());assert_eq!(fs::read(&mine).unwrap(),b"mine");assert_eq!(fs::read(&b).unwrap(),b"edited");
 }
 #[test]fn dragged_files_are_kept_a_while_then_removed(){
  let t=tempfile::tempdir().unwrap();let home=t.path().join("h");let shelf=Shelf::create(&home).unwrap();
  let a=shelf.parcel().unwrap();fs::write(a.join("a.txt"),b"x").unwrap();let b=shelf.parcel().unwrap();assert!(a.exists()&&a!=b);
  drop(shelf);assert!(a.join("a.txt").exists());sweep(&home,RECENT);assert!(a.join("a.txt").exists());
  sweep(&home,Duration::ZERO);assert_eq!(fs::read_dir(&home).unwrap().count(),0);
 }
 #[test]fn file_in_use_is_retried_on_next_start(){
  let t=tempfile::tempdir().unwrap();let l=archive(t.path(),&[("a.txt",b"x")]);
  let home=t.path().join("h");let shelf=Shelf::create(&home).unwrap();
  let p=opened(&shelf,&l,"a.txt",&Settings::default()).unwrap();drop(shelf);
  let held={use std::os::windows::fs::OpenOptionsExt;File::options().read(true).share_mode(1).open(&p).unwrap()};
  sweep(&home,Duration::ZERO);assert!(p.exists());drop(held);
  sweep(&home,Duration::ZERO);assert!(!p.exists());
 }
 #[test]fn sweep_never_touches_unrelated_items(){
  let t=tempfile::tempdir().unwrap();let home=t.path();
  fs::create_dir(home.join("남의 폴더")).unwrap();fs::write(home.join("남의 폴더/x.txt"),b"x").unwrap();fs::write(home.join("y.txt"),b"y").unwrap();
  sweep(home,Duration::ZERO);assert_eq!(files(home).len(),2);
 }
 // 인터넷에서 받은 표시(Zone.Identifier)가 연 파일에도 남아야 Office 제한된 보기 등이 동작한다.
 #[test]fn internet_mark_is_carried_over(){
  let t=tempfile::tempdir().unwrap();let l=archive(t.path(),&[("d/a.txt",b"x")]);
  let ads=|p:&Path|{let mut n=p.as_os_str().to_os_string();n.push(":Zone.Identifier");n};
  let mark=b"[ZoneTransfer]\r\nZoneId=3\r\n";
  // 실제 NTFS가 아니면(Wine 등) 이름을 바꿀 때 표시가 따라오지 않아 확인할 수 없다.
  let (a,b)=(t.path().join("탐침"),t.path().join("탐침2"));fs::write(&a,b"x").unwrap();let _=fs::write(ads(&a),mark);fs::rename(&a,&b).unwrap();
  if fs::read(ads(&b)).is_err(){eprintln!("건너뜀: NTFS 스트림 없음");return}
  fs::write(ads(&l.path),mark).unwrap();
  let shelf=Shelf::create(&t.path().join("h")).unwrap();
  let p=opened(&shelf,&l,"d/a.txt",&Settings::default()).unwrap();assert_eq!(fs::read(ads(&p)).unwrap(),mark);
 }
}
