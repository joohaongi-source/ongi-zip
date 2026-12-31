//! 끌어서 풀기 시험. 실제 끌기(OLE)는 바꿔 끼우고, 고르기·묻기·풀기·정리를 확인한다.
#![allow(non_snake_case)]
use super::*;
use crate::drag_out::{self,End,Parcel};
use super::menu_tests::{context,frame,at};

fn sample(n:&str)->PathBuf{Path::new(env!("CARGO_MANIFEST_DIR")).join("src/testdata").join(n)}
fn wait(s:&mut Screen,ctx:&egui::Context){let t=Instant::now();while s.task.is_some(){s.poll(ctx);assert!(t.elapsed().as_secs()<20);std::thread::sleep(Duration::from_millis(5));}}
fn zip_with(dir:&Path,items:&[(&str,&[u8])])->PathBuf{
 use std::io::Write;let p=dir.join("시험.zip");let mut z=zip::ZipWriter::new(fs::File::create(&p).unwrap());
 for (n,b) in items{z.start_file(*n,zip::write::SimpleFileOptions::default()).unwrap();z.write_all(b).unwrap();}z.finish().unwrap();p
}
fn opened(p:&Path,sel:&[&str])->(egui::Context,Screen){
 let ctx=context();let mut s=Screen{init:true,cfg:Settings::default(),..Default::default()};
 s.load(&ctx,p.into(),String::new());wait(&mut s,&ctx);assert!(s.list.is_some(),"{}",s.msg);
 s.sel=sel.iter().map(|x|x.to_string()).collect();(ctx,s)
}
/// 놓는 순간까지 진행한 것처럼 풀고, 약속한 경로를 돌려준다.
fn drop_ok(out:&mut Vec<PathBuf>)->impl FnOnce(&Arc<Parcel>)->Result<End>+'_{move|p|{assert!(p.paths().iter().all(|x|!x.exists()),"놓기 전에는 풀지 않음");p.fill(&job())?;*out=p.paths().to_vec();Ok(End::Dropped)}}
fn never(_:&Arc<Parcel>)->Result<End>{panic!("끌기를 시작하면 안 됨")}
fn button(pos:Pos2,pressed:bool)->Event{Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Default::default()}}

#[test]fn 고른_파일을_놓으면_그_파일만_풀린다(){
 let t=tempfile::tempdir().unwrap();let p=zip_with(t.path(),&[("가/나/메모.txt",b"hello"),("가/다른.txt",b"x")]);
 let (ctx,mut s)=opened(&p,&["가/나/메모.txt"]);let mut got=vec![];s.pull(&ctx,drop_ok(&mut got));
 assert_eq!(got.len(),1);assert_eq!(leaf(&got[0]),"메모.txt");assert_eq!(fs::read(&got[0]).unwrap(),b"hello");
 assert!(!fs::metadata(&got[0]).unwrap().permissions().readonly(),"받은 파일은 고칠 수 있어야 함");
 assert!(s.msg.is_empty()&&s.dlg.is_empty()&&s.note.contains("끌어서 풀기 완료"),"{} {}",s.msg,s.note);
}
#[test]fn 폴더와_그_안의_파일을_함께_골라도_한_번만_준다(){
 let t=tempfile::tempdir().unwrap();let p=zip_with(t.path(),&[("가/1.txt",b"1"),("가/나/2.txt",b"2"),("가나.txt",b"3")]);
 let (ctx,mut s)=opened(&p,&["가","가/1.txt","가/나","가나.txt"]);let mut got=vec![];s.pull(&ctx,drop_ok(&mut got));
 assert_eq!(got.iter().map(|p|leaf(p)).collect::<Vec<_>>(),["가","가나.txt"]);assert_eq!(fs::read(got[0].join("나/2.txt")).unwrap(),b"2");
}
#[test]fn 제외할_확장자는_건네지_않는다(){
 let t=tempfile::tempdir().unwrap();let p=zip_with(t.path(),&[("a.txt",b"1"),("b.tmp",b"2"),("빈/c.tmp",b"3")]);
 let (ctx,mut s)=opened(&p,&["a.txt","b.tmp","빈"]);s.cfg.exclude="tmp".into();let mut got=vec![];s.pull(&ctx,drop_ok(&mut got));
 assert_eq!(got.iter().map(|p|leaf(p)).collect::<Vec<_>>(),["a.txt","빈"]);assert!(got.iter().all(|p|p.exists()));
 s.sel=Sel::from(["b.tmp".to_owned()]);s.pull(&ctx,never);assert!(s.note.contains("제외할 확장자"));
}
#[test]fn 실행_파일은_먼저_묻고_동의한_뒤에_끌_수_있다(){
 let t=tempfile::tempdir().unwrap();let p=zip_with(t.path(),&[("설치.exe",b"MZ"),("다른.bat",b"x")]);
 let (ctx,mut s)=opened(&p,&["설치.exe"]);s.pull(&ctx,never);assert_eq!(s.dlg,"실행 파일 주의");assert_eq!(s.risk,["설치.exe"]);
 s.dismiss(&ctx);s.pull(&ctx,never);assert_eq!(s.dlg,"실행 파일 주의","취소하면 다음에도 묻는다");
 s.approve(&ctx);assert!(s.task.is_none()&&s.dlg.is_empty()&&s.note.contains("다시 끌어"),"{}",s.note);
 let mut got=vec![];s.pull(&ctx,drop_ok(&mut got));assert_eq!(got.len(),1);
 s.sel=Sel::from(["다른.bat".to_owned()]);s.pull(&ctx,never);assert_eq!(s.dlg,"실행 파일 주의");
}
#[test]fn 암호가_걸렸으면_먼저_묻고_맞으면_다시_끌_수_있다(){
 for f in ["aes.zip","zipcrypto.zip","content.7z"]{
  let (ctx,mut s)=opened(&sample(f),&[]);let name=s.list.as_ref().unwrap().items.iter().find(|x|!x.dir&&x.size>0).unwrap().name.clone();s.sel=Sel::from([name]);
  s.pull(&ctx,never);wait(&mut s,&ctx);assert_eq!(s.dlg,"암호로 열기","{f}");
  s.pass="틀림".into();s.retry(&ctx);wait(&mut s,&ctx);assert_eq!(s.dlg,"암호로 열기","{f}");
  s.pass="ongi123".into();s.retry(&ctx);wait(&mut s,&ctx);assert!(s.dlg.is_empty()&&s.msg.is_empty()&&s.note.contains("다시 끌어"),"{f} {} {}",s.msg,s.note);
  let mut got=vec![];s.pull(&ctx,drop_ok(&mut got));assert!(got[0].metadata().unwrap().len()>0,"{f}");
 }
}
#[test]fn 취소하거나_실패하면_임시_파일을_남기지_않는다(){
 let t=tempfile::tempdir().unwrap();let p=zip_with(t.path(),&[("a.txt",b"1")]);let (ctx,mut s)=opened(&p,&["a.txt"]);
 let seen=std::cell::RefCell::new(PathBuf::new());s.note="끌어서 풀기 완료".into();
 s.pull(&ctx,|p|{*seen.borrow_mut()=parent(&p.paths()[0]).into();Ok(End::Cancelled)});assert!(!seen.borrow().exists()&&s.msg.is_empty()&&s.note.is_empty(),"지난 결과 문구가 남으면 안 됨");
 s.pull(&ctx,|p|{*seen.borrow_mut()=parent(&p.paths()[0]).into();let j=job();j.lock().unwrap().cancel=true;p.fill(&j)?;Ok(End::Dropped)});
 assert!(!seen.borrow().exists()&&s.msg.is_empty()&&s.note.contains("취소"),"{}",s.msg);
 fs::write(&p,b"broken").unwrap();s.pull(&ctx,|p|{*seen.borrow_mut()=parent(&p.paths()[0]).into();p.fill(&job())?;Ok(End::Dropped)});
 assert!(!seen.borrow().exists()&&!s.msg.is_empty());
}
#[test]fn 이름이_너무_길면_시작하기_전에_알린다(){
 let t=tempfile::tempdir().unwrap();let long=format!("{}/a.txt",vec!["가".repeat(60);4].join("/"));let p=zip_with(t.path(),&[(&long,b"1")]);
 let (ctx,mut s)=opened(&p,&[&long]);s.pull(&ctx,never);assert!(s.msg.contains("선택 풀기"),"{}",s.msg);
}
#[test]fn 목록에서_누른_채_옮기면_끌기가_시작된다(){
 let t=tempfile::tempdir().unwrap();let p=zip_with(t.path(),&[("a.txt",b"1"),("b.txt",b"2"),("c.txt",b"3")]);let (ctx,mut s)=opened(&p,&["a.txt","b.txt"]);
 let go=|s:&mut Screen,name:&str|{let q=at(&ctx,s,name);frame(&ctx,s,vec![Event::PointerMoved(q)]);frame(&ctx,s,vec![button(q,true)]);assert!(!s.tug);
  frame(&ctx,s,vec![Event::PointerMoved(q+vec2(30.,15.))]);let r=std::mem::take(&mut s.tug);frame(&ctx,s,vec![button(q+vec2(30.,15.),false)]);r};
 assert!(go(&mut s,"b.txt"));assert_eq!(s.sel.len(),2,"고른 것 중 하나를 끌면 모두 함께");
 assert!(go(&mut s,"c.txt"));assert_eq!(s.sel,Sel::from(["c.txt".to_owned()]),"고르지 않은 것을 끌면 그것만");
}
#[test]fn 메뉴에서_누른_채_목록_위로_옮겨도_끌기가_아니다(){
 let t=tempfile::tempdir().unwrap();let p=zip_with(t.path(),&[("a.txt",b"1")]);let (ctx,mut s)=opened(&p,&["a.txt"]);
 frame(&ctx,&mut s,vec![]);frame(&ctx,&mut s,vec![]);let from=s.bars[0].center();let to=at(&ctx,&mut s,"a.txt");
 frame(&ctx,&mut s,vec![Event::PointerMoved(from)]);frame(&ctx,&mut s,vec![button(from,true)]);
 for i in 1..=8{frame(&ctx,&mut s,vec![Event::PointerMoved(from+(to-from)*(i as f32/8.))]);assert!(!s.tug);}
 frame(&ctx,&mut s,vec![button(to,false)]);assert!(!s.tug);
}
#[test]fn 끌기가_끝나면_버튼을_놓은_상태로_돌아온다(){
 let t=tempfile::tempdir().unwrap();let p=zip_with(t.path(),&[("a.txt",b"1")]);let (ctx,mut s)=opened(&p,&["a.txt"]);
 let q=at(&ctx,&mut s,"a.txt");frame(&ctx,&mut s,vec![Event::PointerMoved(q)]);frame(&ctx,&mut s,vec![button(q,true)]);frame(&ctx,&mut s,vec![Event::PointerMoved(q+vec2(30.,0.))]);
 assert!(ctx.input(|i|i.pointer.primary_down()));s.tug=false;s.pull(&ctx,|_|Ok(End::Cancelled));
 frame(&ctx,&mut s,vec![]);assert!(!ctx.input(|i|i.pointer.primary_down()));
}
#[test]fn 다른_프로그램은_약속한_경로를_읽을_수_있다(){
 let v=vec![PathBuf::from("C:\\가 나\\a.txt"),PathBuf::from("D:\\b")];assert_eq!(drag_out::round_trip(&v).unwrap(),v);
}
#[test]fn 암호_ZIP의_파일을_더블클릭하면_암호를_묻는다(){
 let (ctx,mut s)=opened(&sample("aes.zip"),&[]);let name=s.list.as_ref().unwrap().items.iter().find(|x|!x.dir&&x.name.ends_with("txt")).unwrap().name.clone();
 s.view_item(&ctx,name);wait(&mut s,&ctx);assert_eq!(s.dlg,"암호로 열기","{}",s.msg);
}
