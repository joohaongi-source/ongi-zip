//! 즉시 실행 흐름 시험. 실제 창 없이 화면 코드를 돌려 팝업과 종료 요청까지 확인한다.
use super::*;
use crate::flow;
use std::thread;

pub(super) fn temp()->tempfile::TempDir{tempfile::tempdir().unwrap()}
fn put(dir:&Path,name:&str,body:&[u8])->PathBuf{
 let p=dir.join(name);fs::create_dir_all(parent(&p)).unwrap();fs::write(&p,body).unwrap();p
}
fn names(p:&Path)->Vec<String>{
 let mut v:Vec<_>=scan(p,&Settings::default(),"",&job()).unwrap().items.into_iter().filter(|x|!x.dir).map(|x|x.name).collect();v.sort();v
}
pub(super) fn files(dir:&Path)->Vec<String>{
 let mut v:Vec<_>=fs::read_dir(dir).unwrap().map(|f|f.unwrap().file_name().into_string().unwrap()).collect();v.sort();v
}
pub(super) fn zip_of(dir:&Path,name:&str,items:&[(&str,&[u8])],pw:&str)->PathBuf{
 let src=temp();let v:Vec<_>=items.iter().map(|(n,b)|put(src.path(),n,b)).collect();
 let out=dir.join(name);create(&v,&out,&Settings::default(),pw,&job()).unwrap();out
}
pub(super) fn screen(cfg:Settings,flag:&str,paths:&[&Path])->Screen{
 Screen{init:true,small:flow::small(flag,&cfg),cfg,launch:Some((flag.into(),paths.iter().map(|p|p.to_path_buf()).collect())),..Default::default()}
}
/// 작업이 멈출 때까지 화면을 돌리고, 프로그램이 스스로 닫혔는지 알려 준다.
pub(super) fn drive(s:&mut Screen)->bool{
 let ctx=egui::Context::default();
 let mut fonts=FontDefinitions::default();
 let base=fonts.families[&FontFamily::Proportional].clone();
 fonts.families.insert(FontFamily::Name("ongi-bold".into()),base);ctx.set_fonts(fonts);
 let start=Instant::now();let mut idle=0;
 loop{
  let out=ctx.run(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(1200.,740.))),..Default::default()},|c|s.draw(c));
  if out.viewport_output.values().any(|v|v.commands.contains(&ViewportCommand::Close)){return true}
  idle=if s.task.is_none(){idle+1}else{0};
  if idle>3{return false}
  assert!(start.elapsed()<Duration::from_secs(30),"작업이 끝나지 않음");thread::sleep(Duration::from_millis(5));
 }
}
pub(super) fn quiet(s:&Screen){assert_eq!((s.msg.as_str(),s.dlg),("",""),"팝업이 없어야 함");}

#[test]
#[allow(non_snake_case)]
fn 여기_풀기는_클릭_없이_풀고_닫힌다(){
 let d=temp();let z=zip_of(d.path(),"자료.zip",&[("가.txt",b"1"),("나.txt",b"2")],"");
 let mut s=screen(Settings::default(),"--here",&[&z]);
 assert!(drive(&mut s));quiet(&s);
 assert_eq!(files(d.path()),["가.txt","나.txt","자료.zip"]);
}
#[test]
#[allow(non_snake_case)]
fn 이름_폴더와_자동_풀기는_폴더에_푼다(){
 for flag in ["--named","--auto"]{
  let d=temp();let z=zip_of(d.path(),"자료.zip",&[("가.txt",b"1"),("나.txt",b"2")],"");
  assert!(drive(&mut screen(Settings::default(),flag,&[&z])));
  assert_eq!(files(&d.path().join("자료")),["가.txt","나.txt"]);
 }
}
#[test]
#[allow(non_snake_case)]
fn 지정_폴더에_풀기만_경로_창을_연다(){
 let d=temp();let z=zip_of(d.path(),"a.zip",&[("가.txt",b"1")],"");
 let mut s=screen(Settings{auto:true,..Default::default()},"--choose",&[&z]);
 assert!(!drive(&mut s));assert_eq!(s.dlg,"압축 풀기");assert_eq!(files(d.path()),["a.zip"]);
}
#[test]
#[allow(non_snake_case)]
fn 자동_풀기_버튼은_바로_풀고_앱은_닫지_않는다(){
 let d=temp();let z=zip_of(d.path(),"a.zip",&[("가.txt",b"1")],"");
 let mut s=screen(Settings::default(),"",&[&z]);assert!(!drive(&mut s));
 s.command(&egui::Context::default(),"자동 풀기");
 assert!(!drive(&mut s));quiet(&s);assert!(d.path().join("가.txt").is_file());assert!(s.note.contains("풀기 완료"));
}
#[test]
#[allow(non_snake_case)]
fn 기본값이_자동_풀기면_압축_풀기도_바로_시작한다(){
 let d=temp();let z=zip_of(d.path(),"a.zip",&[("가.txt",b"1")],"");
 let mut s=screen(Settings{auto:true,..Default::default()},"",&[&z]);drive(&mut s);
 s.command(&egui::Context::default(),"압축 풀기");drive(&mut s);quiet(&s);
 assert!(d.path().join("가.txt").is_file());
}
#[test]
#[allow(non_snake_case)]
fn 자동_닫기를_끄면_완료_창이_남고_닫으면_끝난다(){
 let d=temp();let z=zip_of(d.path(),"a.zip",&[("가.txt",b"1")],"");let f=put(d.path(),"나.txt",b"2");
 let off=||Settings{close_pack:false,close_unpack:false,..Default::default()};
 for (flag,p,word) in [("--here",&z,"풀기"),("--zip",&f,"압축"),("--each",&f,"압축")]{
  let mut s=screen(off(),flag,&[p]);assert!(!drive(&mut s),"{flag}");
  assert_eq!((s.dlg,s.msg.as_str()),("작업 완료",""),"{flag}");let e=s.ended.as_ref().unwrap();
  assert!(e.title.contains(word)&&e.folder==d.path(),"{flag} {} {}",e.title,e.folder.display());
  assert!(closes(&mut s,|s,c|s.dismiss(c)),"우클릭 작업은 완료 창을 닫으면 프로그램도 끝난다");assert!(s.dlg.is_empty()&&s.ended.is_none());
 }
 assert!(d.path().join("가.txt").is_file());
}
#[test]
#[allow(non_snake_case)]
fn 프로그램_안에서_한_작업은_완료_창을_닫아도_앱이_남는다(){
 let d=temp();let z=zip_of(d.path(),"a.zip",&[("가.txt",b"1")],"");
 let mut s=screen(Settings{close_unpack:false,..Default::default()},"",&[&z]);assert!(!drive(&mut s));
 let ctx=egui::Context::default();s.command(&ctx,"자동 풀기");assert!(!drive(&mut s));assert_eq!(s.dlg,"작업 완료");
 assert!(!closes(&mut s,|s,c|s.dismiss(c)));quiet(&s);assert!(s.list.is_some());
}
#[test]
#[allow(non_snake_case)]
fn 다음부터_자동으로_닫기는_그_작업의_설정만_켠다(){
 let mut s=Screen{init:true,cfg:Settings{close_pack:false,close_unpack:false,..Default::default()},..Default::default()};
 s.dlg="작업 완료";s.ended=Some(Ended{pack:false,auto:true,..Default::default()});
 assert!(s.settle());assert!(s.cfg.close_unpack&&!s.cfg.close_pack&&s.dlg.is_empty());
 s.ended=Some(Ended::default());assert!(!s.settle(),"고르지 않으면 설정을 저장하지 않는다");
}
/// 창을 닫는 동작을 한 뒤 프로그램 종료를 요청했는지.
fn closes(s:&mut Screen,act:impl FnOnce(&mut Screen,&egui::Context))->bool{
 let ctx=egui::Context::default();let mut act=Some(act);
 let out=ctx.run(RawInput::default(),|c|if let Some(f)=act.take(){f(s,c)});
 let quit=out.viewport_output.values().any(|v|v.commands.contains(&ViewportCommand::Close));quit
}
#[test]
#[allow(non_snake_case)]
fn 같은_파일은_덮어쓰지_않고_둘_다_남긴다(){
 let d=temp();let z=zip_of(d.path(),"a.zip",&[("가.txt",b"new")],"");put(d.path(),"가.txt",b"old");
 assert!(drive(&mut screen(Settings::default(),"--here",&[&z])));
 assert_eq!(fs::read(d.path().join("가.txt")).unwrap(),b"old");
 assert_eq!(fs::read(d.path().join("가 (2).txt")).unwrap(),b"new");
}
#[test]
#[allow(non_snake_case)]
fn 백업_후_덮어쓰기가_기본값이면_묻지_않고_백업을_남긴다(){
 let d=temp();let z=zip_of(d.path(),"a.zip",&[("가.txt",b"new")],"");put(d.path(),"가.txt",b"old");
 let mut s=screen(Settings{collision:2,..Default::default()},"--here",&[&z]);
 assert!(drive(&mut s));quiet(&s);
 assert_eq!(fs::read(d.path().join("가.txt")).unwrap(),b"new");
 assert_eq!(fs::read(d.path().join("가.txt.ongi-backup")).unwrap(),b"old");
}
#[test]
#[allow(non_snake_case)]
fn 경고_확장자가_있을_때만_묻고_동의해야_푼다(){
 let d=temp();let z=zip_of(d.path(),"a.zip",&[("설치.exe",b"MZ"),("가.txt",b"1")],"");
 let mut s=screen(Settings::default(),"--here",&[&z]);
 assert!(!drive(&mut s));assert_eq!(s.dlg,"실행 파일 주의");assert_eq!(s.risk,["설치.exe"]);
 assert_eq!(files(d.path()),["a.zip"]);
 s.approve(&egui::Context::default());assert!(drive(&mut s));
 assert!(d.path().join("설치.exe").is_file());
}
#[test]
#[allow(non_snake_case)]
fn 일괄_풀기도_위험할_때만_묻는다(){
 let d=temp();let a=zip_of(d.path(),"a.zip",&[("가.txt",b"1")],"");let b=zip_of(d.path(),"b.zip",&[("나.bat",b"1")],"");
 let mut s=screen(Settings::default(),"",&[]);s.launch=None;let ctx=egui::Context::default();
 let out=d.path().join("out");
 let plan=|v:Vec<PathBuf>|Plan{files:v,out:out.clone(),..Default::default()};
 s.unpack(&ctx,plan(vec![a.clone()]));drive(&mut s);quiet(&s);assert!(out.join("a/가.txt").is_file());
 s.unpack(&ctx,plan(vec![b]));drive(&mut s);assert_eq!(s.dlg,"실행 파일 주의");assert!(!out.join("b").exists());
}
#[test]
#[allow(non_snake_case)]
fn 암호_압축파일은_암호를_묻고_이어서_푼다(){
 for name in ["a.zip","a.7z"]{
  let d=temp();let z=zip_of(d.path(),name,&[("가.txt",b"hello hello hello hello")],"비밀1");
  let mut s=screen(Settings::default(),"--here",&[&z]);
  assert!(!drive(&mut s));assert_eq!(s.dlg,"암호로 열기","{name}");
  let ctx=egui::Context::default();
  s.pass="틀림".into();s.retry(&ctx);
  assert!(!drive(&mut s));assert!(s.pending.as_ref().unwrap().note.contains("맞지 않"),"{name}");assert_eq!(s.dlg,"암호로 열기","{name}");
  s.pass="비밀1".into();s.retry(&ctx);
  assert!(drive(&mut s),"{name} 암호를 물은 뒤에도 자동으로 닫혀야 함");quiet(&s);assert!(d.path().join("가.txt").is_file(),"{name}");
 }
}
#[test]
#[allow(non_snake_case)]
fn 손상된_파일은_원인과_해결을_알린다(){
 let d=temp();let p=put(d.path(),"bad.zip",b"PK\x03\x04 broken");
 let mut s=screen(Settings::default(),"--here",&[&p]);
 assert!(!drive(&mut s));assert!(s.msg.contains("원인")&&s.msg.contains("해결")&&s.msg.contains("손상"),"{}",s.msg);
}
#[test]
#[allow(non_snake_case)]
fn 여러_파일은_하나로_묶고_번호를_붙인다(){
 let d=temp();let dir=d.path().join("여행");let a=put(&dir,"a.txt",b"1");let b=put(&dir,"b.txt",b"2");
 for flag in ["--zip","--quick","--new"]{let mut s=screen(Settings::default(),flag,&[&a,&b]);assert!(drive(&mut s));quiet(&s);}
 assert_eq!(files(&dir),["a.txt","b.txt","여행 (2).zip","여행 (3).zip","여행.zip"]);
 for n in ["여행.zip","여행 (2).zip","여행 (3).zip"]{assert_eq!(names(&dir.join(n)),["a.txt","b.txt"]);}
}
#[test]
#[allow(non_snake_case)]
fn 각각_압축은_항목마다_하나씩_만든다(){
 let d=temp();let a=put(d.path(),"a.txt",b"1");let b=put(d.path(),"폴더/b.txt",b"2");
 let mut s=screen(Settings::default(),"--each",&[&a,parent(&b)]);assert!(drive(&mut s));quiet(&s);
 assert_eq!(files(d.path()),["a.txt","a.txt.zip","폴더","폴더.zip"]);
}
#[test]
#[allow(non_snake_case)]
fn 압축하기는_기본_형식을_따르고_7z는_항상_7z다(){
 let d=temp();let a=put(d.path(),"a.txt",b"1");
 assert!(drive(&mut screen(Settings{format:3,..Default::default()},"--new",&[&a])));
 assert!(drive(&mut screen(Settings::default(),"--7z",&[&a])));
 assert!(drive(&mut screen(Settings{format:3,..Default::default()},"--quick",&[&a])));
 assert_eq!(files(d.path()),["a.7z","a.tar.gz","a.txt","a.zip"]);
}
#[test]
#[allow(non_snake_case)]
fn 설정_창은_선택했을_때만_열린다(){
 let d=temp();let a=put(d.path(),"a.txt",b"1");
 for (flag,quick) in [("--setup",true),("--new",false)]{
  let mut s=screen(Settings{quick_zip:quick,..Default::default()},flag,&[&a]);
  assert!(!drive(&mut s));assert_eq!(s.dlg,"새 압축");assert_eq!(s.paths,[a.clone()]);
 }
 assert_eq!(files(d.path()),["a.txt"]);
}
#[test]
#[allow(non_snake_case)]
fn 따로_실행된_프로그램은_한_묶음이_된다(){
 let d=temp();let q=d.path().join("queue");
 let workers:Vec<_>=(0..12).map(|i|{let q=q.clone();thread::spawn(move||{
  thread::sleep(Duration::from_millis(i*15));
  flow::collect(&q,"--zip",&[PathBuf::from(format!("C:\\{i:02}.txt"))],Duration::from_millis(400))})}).collect();
 let got:Vec<_>=workers.into_iter().filter_map(|w|w.join().unwrap()).collect();
 assert_eq!(got.len(),1,"한 프로그램만 작업해야 함");
 assert_eq!(got[0],(0..12).map(|i|PathBuf::from(format!("C:\\{i:02}.txt"))).collect::<Vec<_>>());
 // 다음 실행에 이전 목록이 섞이지 않아야 한다.
 assert_eq!(flow::collect(&q,"--zip",&["C:\\z".into()],Duration::from_millis(50)),Some(vec!["C:\\z".into()]));
}
#[test]
#[allow(non_snake_case)]
fn 모으기에_실패해도_작업은_진행한다(){
 let d=temp();let blocked=put(d.path(),"file",b"");
 assert_eq!(flow::collect(&blocked,"--zip",&["C:\\a".into()],Duration::from_millis(50)),Some(vec!["C:\\a".into()]));
}
#[test]
#[allow(non_snake_case)]
fn 이중_확장자에도_번호가_앞에_붙는다(){
 let d=temp();let p=put(d.path(),"a.tar.gz",b"");
 assert_eq!(leaf(&flow::free_path(&p)),"a (2).tar.gz");
}
#[test]
#[allow(non_snake_case)]
fn 한_파일_형식은_묶음이면_zip으로_바꾼다(){
 let d=temp();let a=put(d.path(),"a.txt",b"1");let two=[a.clone(),a.clone()];
 assert_eq!(flow::holds(&[a],"gz"),"gz");assert_eq!(flow::holds(&two,"gz"),"zip");
 assert_eq!(flow::holds(&[d.path().into()],"xz"),"zip");assert_eq!(flow::holds(&two,"7z"),"7z");
}
#[test]
#[allow(non_snake_case)]
fn 공간이_모자라면_이유와_해결을_알린다(){
 assert!(flow::space(10,20).is_ok());
 let e=flow::explain(&flow::space(3<<30,1<<30).unwrap_err());
 assert!(e.contains("저장 공간")&&e.contains("3.00 GB")&&e.contains("해결"),"{e}");
}
#[test]
#[allow(non_snake_case)]
fn 오류를_쉬운_말로_바꾼다(){
 for (code,word) in [(112,"저장 공간"),(5,"권한"),(32,"사용 중")]{
  let e=flow::explain(&anyhow::Error::from(std::io::Error::from_raw_os_error(code)).context("저장 중 중단"));
  assert!(e.contains(word)&&e.contains("해결"),"{code} {e}");
 }
}
#[test]
#[allow(non_snake_case)]
fn 예전_설정은_한_번만_자동_닫기로_옮긴다(){
 let d=temp();let p=put(d.path(),"s.json",br#"{"close_pack":false,"close_unpack":false,"format":1}"#);
 let mut s=Settings::load_at(&p);assert!(s.close_pack&&s.close_unpack&&s.format==1);
 s.close_unpack=false;s.save_at(&p).unwrap();assert!(!Settings::load_at(&p).close_unpack);
}
#[test]
#[allow(non_snake_case)]
fn 여러_압축파일은_차례로_풀고_실패한_것만_알린다(){
 let d=temp();let a=zip_of(d.path(),"a.zip",&[("같음.txt",b"1")],"");let b=zip_of(d.path(),"b.zip",&[("같음.txt",b"2")],"");
 let mut s=screen(Settings::default(),"--here",&[&a,&b]);assert!(drive(&mut s));quiet(&s);
 assert_eq!(files(d.path()),["a.zip","b.zip","같음 (2).txt","같음.txt"]);
 let bad=put(d.path(),"c.zip",b"PK broken");
 let mut s=screen(Settings::default(),"--named",&[&bad,&a]);assert!(!drive(&mut s));
 assert!(s.msg.contains("2개 중 1개")&&s.msg.contains("c.zip")&&s.msg.contains("손상"),"{}",s.msg);
 assert!(d.path().join("a/같음.txt").is_file());
}
#[test]
#[allow(non_snake_case)]
fn 작업을_취소하면_팝업_없이_닫힌다(){
 let d=temp();let z=zip_of(d.path(),"a.zip",&[("가.txt",b"1")],"");
 let mut s=screen(Settings::default(),"--here",&[&z]);let (tx,rx)=mpsc::channel();
 s.launch=None;s.oneshot=true;s.start(&egui::Context::default(),move|j|{rx.recv()?;checkpoint(j)?;unreachable!()});
 s.task.as_ref().unwrap().j.lock().unwrap().cancel=true;tx.send(()).unwrap();
 assert!(drive(&mut s));quiet(&s);assert_eq!(files(d.path()),["a.zip"]);
}
#[test]
#[allow(non_snake_case)]
fn 우클릭_즉시_실행만_작은_작업창을_쓴다(){
 use flow::Work::*;let s=Settings::default();
 for f in ["--zip","--quick","--7z","--each","--new"]{assert_eq!(flow::small(f,&s),Some(Pack),"{f}");}
 for f in ["--here","--auto","--named","--choose"]{assert_eq!(flow::small(f,&s),Some(Unpack),"{f}");}
 assert_eq!(flow::small("--test",&s),Some(Test));
 for f in ["","--setup"]{assert_eq!(flow::small(f,&s),None,"{f}");}
 assert_eq!(flow::small("--new",&Settings{quick_zip:false,..Default::default()}),None);
}
#[test]
#[allow(non_snake_case)]
fn 새_하위_메뉴는_파일_하나여도_기다리지_않는다(){
 for f in ["--zip","--7z","--setup"]{
  let t=Instant::now();let got=flow::launch(vec![f.into(),"C:\\a.txt".into()]).unwrap().unwrap();
  assert_eq!(got,(f.to_owned(),vec![PathBuf::from("C:\\a.txt")]));assert!(t.elapsed()<Duration::from_millis(200),"{f}");
 }
}
#[test]
#[allow(non_snake_case)]
fn 작업창_옵션은_환경설정에_남고_압축과_풀기를_구별한다(){
 use super::menu_tests::{context,tap,wait};
 Settings::default().save().unwrap(); // 앞선 시험이 같은 번호로 남긴 설정을 지운다
 let d=temp();let z=zip_of(d.path(),"a.zip",&[("가.txt",b"1")],"");let f=put(d.path(),"나.txt",b"2");let ctx=context();
 for (flag,p) in [("--zip",&f),("--here",&z)]{
  let mut s=screen(Settings::default(),flag,&[p]);s.launch=None;s.small_start();s.oneshot=true;
  let (tx,rx)=mpsc::channel::<()>();let to=d.path().to_path_buf();let pack=flag=="--zip";
  s.start(&ctx,move|_|{let _=rx.recv();Ok(if pack{Done::Packed(to.join("x.zip"),String::new(),String::new())}else{Done::Extracted(to,vec![],String::new())})});
  tap(&ctx,&mut s,"끝나면 폴더 열기");tap(&ctx,&mut s,"끝나면 자동으로 닫기");
  let c=Settings::load();
  if pack{assert!(c.open_pack&&!c.close_pack&&!c.open&&c.close_unpack)}else{assert!(c.open&&!c.close_unpack)}
  s.after=false;
  // 환경설정을 보는 동안 작업이 끝나도 화면을 빼앗지 않고, 닫으면 완료 화면이 나온다.
  s.edit=s.cfg.clone();s.dlg="환경설정";tx.send(()).unwrap();wait(&ctx,&mut s,20);
  assert_eq!(s.dlg,"환경설정");assert!(s.task.is_some());
  tap(&ctx,&mut s,"취소");wait(&ctx,&mut s,5);assert_eq!(s.dlg,"작업 완료","{flag}");
  // 완료 화면에서 환경설정을 열었다 닫아도 완료 화면으로 돌아온다.
  s.dlg="환경설정";tap(&ctx,&mut s,"취소");wait(&ctx,&mut s,3);assert_eq!(s.dlg,"작업 완료","{flag}");
  assert!(closes(&mut s,|s,c|s.dismiss(c)));
 }
}
#[test]
#[allow(non_snake_case)]
fn 작업창에서_물음을_취소하면_빈_창을_남기지_않고_끝난다(){
 let d=temp();let a=zip_of(d.path(),"a.zip",&[("설치.exe",b"MZ")],"");let b=zip_of(d.path(),"b.zip",&[("가.txt",b"1")],"비밀");
 for (p,flag,dlg) in [(&a,"--here","실행 파일 주의"),(&b,"--here","암호로 열기"),(&b,"--choose","압축 풀기")]{
  let mut s=screen(Settings::default(),flag,&[p]);assert!(!drive(&mut s));assert_eq!(s.dlg,dlg);
  s.dismiss(&egui::Context::default());assert!(drive(&mut s),"{dlg}");
 }
 assert_eq!(files(d.path()),["a.zip","b.zip"]);
}
#[test]
#[allow(non_snake_case)]
fn 압축파일_검사는_결과를_보여_주고_확인하면_끝난다(){
 let d=temp();let z=zip_of(d.path(),"a.zip",&[("가.txt",b"1")],"");
 let mut s=screen(Settings::default(),"--test",&[&z]);assert!(!drive(&mut s));assert!(s.msg.contains("검사 통과"),"{}",s.msg);
 s.msg.clear();assert!(drive(&mut s));
}
#[test]
#[allow(non_snake_case)]
fn 바로_하는_작업은_창보다_먼저_시작한다(){
 let d=temp();let f=put(d.path(),"글.txt",b"1");let z=zip_of(d.path(),"자료.zip",&[("가.txt",b"1"),("나.txt",b"2")],"");
 for (flag,p) in [("--zip",&f),("--named",&z)]{
  let mut s=screen(Settings::default(),flag,&[p]);s.head_start();assert!(s.launch.is_none());
  let t=Instant::now();while !s.over(){assert!(t.elapsed()<Duration::from_secs(10));thread::sleep(Duration::from_millis(2));}
  assert!(s.task.is_none());quiet(&s);
 }
 assert!(d.path().join("글.zip").exists());assert_eq!(files(&d.path().join("자료")),["가.txt","나.txt"]);
 // 먼저 물어야 하는 것은 창이 뜬 뒤에 그대로 묻는다.
 for flag in ["--setup","--choose","--test",""]{let mut s=screen(Settings::default(),flag,&[&z]);assert!(s.head_start().is_none()&&s.task.is_none()&&s.launch.is_some());}
 let locked=zip_of(d.path(),"잠김.zip",&[("가.txt",b"1")],"pw");let mut s=screen(Settings::default(),"--here",&[&locked]);s.head_start();assert!(!drive(&mut s));assert_eq!(s.dlg,"암호로 열기");assert!(!s.over());
 let keep=Settings{close_pack:false,..Default::default()};let mut s=screen(keep,"--zip",&[&f]);s.head_start();assert!(!drive(&mut s));assert!(!s.over());assert_eq!(s.dlg,"작업 완료");
 let risky=zip_of(d.path(),"실행.zip",&[("a.exe",b"1")],"");let mut s=screen(Settings::default(),"--named",&[&risky]);s.head_start();assert!(!drive(&mut s));assert_eq!(s.dlg,"실행 파일 주의");assert!(!d.path().join("실행").exists());
}
#[test]
#[allow(non_snake_case)]
fn 금방_끝날_작업만_창을_미룬다(){
 let ms=Duration::from_millis;let p=|title:&str,done:u64|Progress{title:title.into(),done,total:100,..Default::default()};
 assert!(soon(&p("압축 중",0),ms(150)));assert!(soon(&p("압축 중",50),ms(500)));assert!(!soon(&p("압축 중",5),ms(250)));assert!(!soon(&p("압축 중",99),ms(1250)));
 assert!(soon(&p("무결성 검사",0),ms(900)));assert!(soon(&p("목록 읽기",0),ms(900)));assert!(soon(&p("대상 분석",0),ms(300)));assert!(!soon(&p("대상 분석",0),ms(450)));assert!(!soon(&p("무결성 검사",99),ms(1250)));assert!(!soon(&Progress::default(),ms(250)));
}
#[test]
#[allow(non_snake_case)]
fn 창이_뜨기_전에_끝난_작업은_창을_기다리지_않고_마친다(){
 static LEFT:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);fn quit(){LEFT.fetch_add(1,Ordering::SeqCst);}
 let d=temp();let f=put(d.path(),"글.txt",b"1");let z=zip_of(d.path(),"자료.zip",&[("가.txt",b"1")],"");
 let locked=zip_of(d.path(),"잠김.zip",&[("가.txt",b"1")],"pw");let risky=zip_of(d.path(),"실행.zip",&[("a.exe",b"1")],"");
 let open=Settings{close_pack:false,close_unpack:false,..Default::default()};
 // 성공했고 자동으로 닫게 해 둔 것만 바로 마친다. 물을 것, 보여 줄 것, 실패는 창이 맡는다.
 for (cfg,flag,p,stay,n) in [(Settings::default(),"--zip",&f,false,1),(Settings::default(),"--named",&z,false,1),(Settings::default(),"--zip",&f,true,0),
  (open.clone(),"--zip",&f,false,0),(open,"--named",&z,false,0),(Settings::default(),"--here",&locked,false,0),(Settings::default(),"--named",&risky,false,0)]{
  LEFT.store(0,Ordering::SeqCst);let mut s=screen(cfg,flag,&[p]);s.prepare();let (flag,v)=s.launch.take().unwrap();
  s.oneshot=true;s.may_leave();if let Some(e)=&mut *s.early.lock().unwrap(){e.quit=quit;}if stay{s.stay();}
  s.open_with(&egui::Context::default(),&flag,v);drive(&mut s);assert_eq!(LEFT.load(Ordering::SeqCst),n,"{flag} {} {stay}",p.display());
 }
}
