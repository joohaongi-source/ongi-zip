//! 화면 없이 Screen 상태만 움직여 보는 시험입니다.
use super::*;
fn sample(n:&str)->PathBuf{Path::new(env!("CARGO_MANIFEST_DIR")).join("src/testdata").join(n)}
fn wait(s:&mut Screen,ctx:&egui::Context){let t=Instant::now();while s.task.is_some(){s.poll(ctx);assert!(t.elapsed().as_secs()<20);std::thread::sleep(Duration::from_millis(5));}}
fn answer(s:&mut Screen,ctx:&egui::Context,pw:&str){assert_eq!(s.dlg,"암호로 열기");assert!(s.msg.is_empty(),"{}",s.msg);s.pass=pw.into();s.retry(ctx);wait(s,ctx);}
fn count(p:&Path)->usize{walkdir::WalkDir::new(p).into_iter().filter(|e|e.as_ref().unwrap().file_type().is_file()).count()}

#[test]fn extracting_locked_zip_asks_until_password_is_right(){
 for f in ["zipcrypto.zip","aes.zip","content.7z"]{
  let ctx=egui::Context::default();let mut s=Screen::default();let t=tempfile::tempdir().unwrap();
  s.load(&ctx,sample(f),String::new());wait(&mut s,&ctx);assert!(s.list.is_some()&&s.dlg.is_empty(),"{f}");
  let list=s.list.clone();s.unpack(&ctx,Plan{list,out:t.path().into(),..Default::default()});wait(&mut s,&ctx);
  answer(&mut s,&ctx,"wrong");assert_eq!(count(t.path()),0);
  answer(&mut s,&ctx,"ongi123");
  assert!(s.dlg.is_empty()&&s.pending.is_none(),"{f}");assert_eq!(count(t.path()),2,"{f}");
  assert_eq!(s.key,"ongi123","맞은 암호는 이 파일을 여는 동안 다시 묻지 않음");
 }
}
#[test]fn opening_locked_names_keeps_requested_action(){
 let ctx=egui::Context::default();let mut s=Screen{action:"압축 풀기".into(),..Default::default()};
 s.load(&ctx,sample("header.7z"),String::new());wait(&mut s,&ctx);
 answer(&mut s,&ctx,"wrong");answer(&mut s,&ctx,"ongi123");
 assert_eq!(s.dlg,"압축 풀기");assert_eq!(s.pass,"ongi123");
}
#[test]fn broken_7z_shows_error_instead_of_password_window(){
 let t=tempfile::tempdir().unwrap();let p=t.path().join("bad.7z");fs::write(&p,b"not an archive at all, really not").unwrap();
 let ctx=egui::Context::default();let mut s=Screen::default();s.load(&ctx,p,String::new());wait(&mut s,&ctx);
 assert!(s.dlg.is_empty()&&!s.msg.is_empty()&&s.pending.is_none());
}
#[test]fn verify_asks_for_password(){
 let ctx=egui::Context::default();let mut s=Screen::default();
 s.load(&ctx,sample("aes.zip"),String::new());wait(&mut s,&ctx);
 s.command(&ctx,"압축파일 검사");wait(&mut s,&ctx);answer(&mut s,&ctx,"ongi123");
 assert!(s.msg.contains("통과"),"{}",s.msg);
}
fn dirs(p:&Path)->Vec<String>{let mut v:Vec<_>=fs::read_dir(p).unwrap().map(|e|e.unwrap().file_name().into_string().unwrap()).collect();v.sort();v}
fn batch(s:&mut Screen,ctx:&egui::Context,v:Vec<PathBuf>,out:&Path){s.unpack(ctx,Plan{files:v,out:out.into(),..Default::default()});wait(s,ctx);}
#[test]fn batch_asks_last_and_never_extracts_twice(){
 let ctx=egui::Context::default();let mut s=Screen::default();let t=tempfile::tempdir().unwrap();
 batch(&mut s,&ctx,["header.7z","aes.zip","plain.zip","plain.7z"].map(sample).to_vec(),t.path());
 assert_eq!(dirs(t.path()),["plain","plain (2)"],"암호 없는 것부터 끝냄");
 answer(&mut s,&ctx,"wrong");answer(&mut s,&ctx,"ongi123");
 assert_eq!(dirs(t.path()),["aes","header","plain","plain (2)"]);assert_eq!(count(t.path()),8);
 assert!(s.msg.is_empty()&&s.key.is_empty()&&s.pending.is_none());assert!(s.note.contains("4개"),"{}",s.note);
}
#[test]fn batch_handles_different_passwords(){
 let ctx=egui::Context::default();let mut s=Screen::default();let t=tempfile::tempdir().unwrap();
 let src=t.path().join("글.txt");fs::write(&src,b"other").unwrap();let other=t.path().join("other.7z");
 create(&[src],&other,&Settings::default(),"둘째 암호",&job()).unwrap();let out=t.path().join("out");
 batch(&mut s,&ctx,vec![sample("header.7z"),other],&out);
 answer(&mut s,&ctx,"ongi123");answer(&mut s,&ctx,"둘째 암호");
 assert_eq!(dirs(&out),["header","other"]);assert!(s.dlg.is_empty()&&s.msg.is_empty());
}
#[test]fn batch_cancel_reports_only_the_locked_file(){
 let ctx=egui::Context::default();let mut s=Screen::default();let t=tempfile::tempdir().unwrap();
 batch(&mut s,&ctx,["aes.zip","plain.zip"].map(sample).to_vec(),t.path());
 assert_eq!(s.dlg,"암호로 열기");s.dismiss(&ctx);wait(&mut s,&ctx);
 assert_eq!(dirs(t.path()),["plain"]);assert!(s.dlg.is_empty()&&s.pending.is_none());
 assert!(s.msg.contains("2개 중 1개")&&s.msg.contains("aes.zip")&&s.msg.contains("암호")&&!s.msg.contains("plain"),"{}",s.msg);
}
#[test]fn exe_inside_locked_archive_still_warns_after_password(){
 let ctx=egui::Context::default();let mut s=Screen::default();let t=tempfile::tempdir().unwrap();
 let src=t.path().join("설치.exe");fs::write(&src,b"MZ").unwrap();let z=t.path().join("프로그램.7z");
 create(&[src],&z,&Settings::default(),"비밀",&job()).unwrap();let out=t.path().join("out");
 batch(&mut s,&ctx,vec![sample("plain.zip"),z],&out);answer(&mut s,&ctx,"비밀");
 assert_eq!(s.dlg,"실행 파일 주의");assert_eq!(dirs(&out),["plain"]);
 s.approve(&ctx);wait(&mut s,&ctx);assert!(s.dlg.is_empty()&&s.msg.is_empty());assert_eq!(dirs(&out),["plain","프로그램"]);
}
#[test]fn failed_save_returns_to_the_chosen_files(){
 let ctx=egui::Context::default();let mut s=Screen::default();let t=tempfile::tempdir().unwrap();
 let (src,gone)=(t.path().join("글.txt"),t.path().join("지워진 파일.txt"));fs::write(&src,b"text").unwrap();
 s.show_new(vec![src.clone(),gone.clone()]);s.pack.level=4;s.pass="비밀".into();
 s.pack_to(&ctx,t.path().join("결과.zip"));wait(&mut s,&ctx);
 assert!(!s.msg.is_empty());assert_eq!(s.dlg,"새 압축");assert_eq!(s.paths,[src,gone]);assert_eq!((s.pack.level,s.pass.as_str()),(4,"비밀"));
 assert!(!t.path().join("결과.zip").exists());
 s.msg.clear();s.paths.pop();s.pack_to(&ctx,t.path().join("결과.zip"));wait(&mut s,&ctx);
 assert!(t.path().join("결과.zip").is_file());assert!(s.dlg.is_empty()&&s.list.is_some());
}
#[test]fn damaged_file_is_still_reported_after_exe_warning(){
 let ctx=egui::Context::default();let mut s=Screen::default();let t=tempfile::tempdir().unwrap();
 let src=t.path().join("설치.exe");fs::write(&src,b"MZ").unwrap();let z=t.path().join("프로그램.zip");
 create(&[src],&z,&Settings::default(),"",&job()).unwrap();let bad=t.path().join("손상.zip");fs::write(&bad,b"PK broken").unwrap();let out=t.path().join("out");
 batch(&mut s,&ctx,vec![bad,z],&out);assert_eq!(s.dlg,"실행 파일 주의");
 s.approve(&ctx);wait(&mut s,&ctx);assert_eq!(dirs(&out),["프로그램"]);
 assert!(s.msg.contains("2개 중 1개")&&s.msg.contains("손상.zip"),"{}",s.msg);
}
