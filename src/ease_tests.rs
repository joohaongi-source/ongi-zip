//! 쓰기 편하게 한 기능의 시험: "(2)" 폴더, Shift로 고르기, 푼 결과 찾기.
use super::*;use super::flow_tests::*;
use super::menu_tests::{at,context,frame};
fn put(d:&Path,n:&str,b:&[u8]){let p=d.join(n);fs::create_dir_all(parent(&p)).unwrap();fs::write(p,b).unwrap();}
/// 맨 위에 '사진' 폴더 하나만 있는 압축파일.
fn album(d:&Path)->PathBuf{let t=temp();put(t.path(),"사진/가.txt",b"new");put(t.path(),"사진/안/나.txt",b"2");let z=d.join("앨범.zip");create(&[t.path().join("사진")],&z,&Settings::default(),"",&job()).unwrap();z}
fn with(collision:usize)->Settings{Settings{collision,..Default::default()}}

#[test]#[allow(non_snake_case)]
fn 이름_폴더가_있으면_번호를_붙인_새_폴더에_푼다(){
 for flag in ["--named","--auto"]{
  let d=temp();let z=zip_of(d.path(),"자료 v1.2.zip",&[("가.txt",b"new"),("나.txt",b"2")],"");put(d.path(),"자료 v1.2/가.txt",b"old");
  for _ in 0..2{let mut s=screen(with(0),flag,&[&z]);assert!(drive(&mut s));quiet(&s);}
  assert_eq!(files(d.path()),["자료 v1.2","자료 v1.2 (2)","자료 v1.2 (3)","자료 v1.2.zip"],"{flag}");
  assert_eq!(files(&d.path().join("자료 v1.2")),["가.txt"]);assert_eq!(files(&d.path().join("자료 v1.2 (3)")),["가.txt","나.txt"]);
 }
}
#[test]#[allow(non_snake_case)]
fn 압축파일_안의_폴더와_같은_폴더가_있어도_섞지_않는다(){
 for flag in ["--auto","--here"]{
  let d=temp();let z=album(d.path());put(d.path(),"사진/가.txt",b"old");
  let mut s=screen(with(0),flag,&[&z]);assert!(drive(&mut s));quiet(&s);
  assert_eq!(files(&d.path().join("사진")),["가.txt"]);assert_eq!(files(&d.path().join("사진 (2)")),["가.txt","안"]);
  assert_eq!(fs::read(d.path().join("사진 (2)/가.txt")).unwrap(),b"new");assert_eq!(s.last,Some(d.path().join("사진 (2)")));
 }
}
#[test]#[allow(non_snake_case)]
fn 덮어쓰기와_건너뛰기를_고른_사람은_있던_폴더에_이어서_푼다(){
 for (mode,want) in [(1,&b"old"[..]),(2,b"new")]{
  let d=temp();let z=album(d.path());put(d.path(),"사진/가.txt",b"old");
  assert!(drive(&mut screen(with(mode),"--auto",&[&z])));assert_eq!(files(d.path()),["사진","앨범.zip"]);
  assert_eq!(fs::read(d.path().join("사진/가.txt")).unwrap(),want);assert!(d.path().join("사진/안/나.txt").is_file());
  put(d.path(),"앨범/x",b"");assert!(drive(&mut screen(with(mode),"--named",&[&z])));assert!(d.path().join("앨범/사진/가.txt").is_file()&&!d.path().join("앨범 (2)").exists());
 }
}
#[test]#[allow(non_snake_case)]
fn 일부만_꺼낼_때는_있던_폴더에_넣는다(){
 let d=temp();let z=album(d.path());fs::create_dir(d.path().join("사진")).unwrap();let l=scan(&z,&with(0),"",&job()).unwrap();
 let s=flow::spot(&l,&Sel::from(["사진/가.txt".to_owned()]),d.path(),0,&with(0));assert!(s.root.is_none());assert_eq!(s.found,[d.path().join("사진")]);
}
#[test]#[allow(non_snake_case)]
fn 푼_결과가_있는_폴더를_알려_준다(){
 let d=temp();let z=album(d.path());let mut s=screen(Settings::default(),"",&[&z]);drive(&mut s);
 s.command(&egui::Context::default(),"자동 풀기");drive(&mut s);
 assert_eq!(s.last,Some(d.path().join("사진")),"섞인 폴더가 아니라 푼 폴더를 연다");assert!(s.note.contains("풀기 완료")&&s.note.contains("사진"),"{}",s.note);
 let l=s.list.clone().unwrap();assert_eq!(s.auto_place(&l),d.path().join("사진 (2)").display().to_string(),"다음에 풀 곳도 바로 바뀐다");
 let ctx=context();at(&ctx,&mut s,"푼 폴더 열기");
 s.note="다른 안내".into();assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||at(&ctx,&mut s,"푼 폴더 열기"))).is_err());
 // 파일 하나면 번호가 붙은 실제 이름까지 안다.
 let a=zip_of(d.path(),"a.zip",&[("글.txt",b"1")],"");put(d.path(),"글.txt",b"0");let l=scan(&a,&with(0),"",&job()).unwrap();
 let p=flow::spot(&l,&Sel::new(),d.path(),1,&with(0));assert_eq!(p.found,[d.path().join("글 (2).txt")]);assert_eq!(flow::home(&p.found,&p.out),d.path());
 // 여러 압축파일은 푼 것을 모두 기억한다.
 let mut s=screen(Settings{close_unpack:false,..Default::default()},"--named",&[&z,&a]);assert!(!drive(&mut s));
 let (_,home,found)=s.found.clone().unwrap();assert_eq!(home,d.path());assert_eq!(found,[d.path().join("앨범"),d.path().join("a")]);
}
#[test]#[allow(non_snake_case)]
fn 작업창에_푸는_곳이_보인다(){
 let d=temp();let z=album(d.path());let l=Arc::new(scan(&z,&with(0),"",&job()).unwrap());let j=job();
 tell(&j,d.path(),&flow::spot(&l,&Sel::new(),d.path(),2,&with(0)).found);let t=j.lock().unwrap().detail.clone();assert!(t.starts_with("푸는 곳")&&t.ends_with("앨범"),"{t}");
 assert_eq!(flow::tail(Path::new(r"C:\긴 폴더\사진"),5),r"…더\사진".replace("…더","…폴더"));
}
#[test]#[allow(non_snake_case)]
fn Shift로_사이에_있는_것을_모두_고른다(){
 let ctx=context();let mut s=Screen{init:true,..Default::default()};s.cfg=Settings::default();
 let names=["1.txt","2.txt","3.txt","4.txt","5.txt","6.txt"];
 s.accept(List{path:"C:\\시험\\자료.zip".into(),items:names.iter().map(|n|Item{name:n.to_string(),..Default::default()}).collect(),..Default::default()},String::new());
 let hit=|s:&mut Screen,name:&str,shift:bool,ctrl:bool|{let pos=at(&ctx,s,name);let modifiers=Modifiers{shift,ctrl,command:ctrl,..Default::default()};
  let mut go=|events:Vec<Event>|{let raw=RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(1200.,740.))),events,modifiers,..Default::default()};let _=ctx.run(raw,|c|s.draw(c));};
  go(vec![Event::PointerMoved(pos)]);for pressed in [true,false]{go(vec![Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers}]);}
  let v:Vec<_>=s.sel.iter().map(|n|n[..1].to_owned()).collect();v.concat()};
 assert_eq!(hit(&mut s,"2.txt",false,false),"2");assert_eq!(hit(&mut s,"4.txt",true,false),"234");
 assert_eq!(hit(&mut s,"1.txt",true,false),"12","처음 누른 항목을 기준으로 다시 고른다");
 assert_eq!(hit(&mut s,"5.txt",false,true),"125");assert_eq!(hit(&mut s,"6.txt",true,true),"1256","Ctrl+Shift는 더한다");
 assert_eq!(hit(&mut s,"3.txt",false,false),"3");
 // 기준 항목이 안 보이면 그냥 누른 것과 같다.
 assert_eq!((s.dlg,s.msg.as_str()),("",""),"빠르게 골라도 파일이 열리지 않는다");s.mark=Some("없음".into());assert_eq!(hit(&mut s,"4.txt",true,false),"4");frame(&ctx,&mut s,vec![]);
}
