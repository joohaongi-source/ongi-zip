//! 메뉴 점검 시험. 못 쓰는 메뉴와 중복이 다시 생기지 않는지, 우클릭과 단축키가 맞게 움직이는지 본다.
use super::*;

fn list(names:&[&str])->List{
 List{path:"C:\\시험\\자료.zip".into(),items:names.iter().map(|n|Item{name:n.to_string(),..Default::default()}).collect(),..Default::default()}
}
fn opened(names:&[&str])->Screen{
 let mut s=Screen{init:true,..Default::default()};s.cfg=Settings::default();s.accept(list(names),String::new());s
}
pub(super) fn context()->egui::Context{
 let ctx=egui::Context::default();let mut fonts=FontDefinitions::default();
 let base=fonts.families[&FontFamily::Proportional].clone();
 fonts.families.insert(FontFamily::Name("ongi-bold".into()),base);ctx.set_fonts(fonts);ctx
}
pub(super) fn frame(ctx:&egui::Context,s:&mut Screen,events:Vec<Event>)->FullOutput{
 let mut raw=RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(1200.,740.))),events,..Default::default()};
 s.menu_input(&mut raw);ctx.run(raw,|c|s.draw(c))
}
fn walk(s:&Shape,out:&mut Vec<(String,Pos2)>){match s{
 Shape::Text(t)=>out.push((t.galley.text().to_owned(),t.visual_bounding_rect().center())),
 Shape::Vec(v)=>for x in v{walk(x,out)},_=>()}}
/// 화면에 실제로 그려진 글자와 위치.
fn texts(o:&FullOutput)->Vec<(String,Pos2)>{let mut v=vec![];for s in &o.shapes{walk(&s.shape,&mut v)}v}
/// 목록은 왼쪽 폴더 트리와 도구 모음을 뺀 가운데 영역에서만 찾는다.
pub(super) fn at(ctx:&egui::Context,s:&mut Screen,text:&str)->Pos2{
 frame(ctx,s,vec![]);let o=frame(ctx,s,vec![]);
 texts(&o).into_iter().find(|(t,p)|t==text&&p.y>100.).unwrap_or_else(||panic!("화면에 없음: {text}")).1
}
fn click(ctx:&egui::Context,s:&mut Screen,pos:Pos2,button:PointerButton){
 frame(ctx,s,vec![Event::PointerMoved(pos)]);
 for pressed in [true,false]{frame(ctx,s,vec![Event::PointerButton{pos,button,pressed,modifiers:Default::default()}]);}
}
fn press(ctx:&egui::Context,s:&mut Screen,key:Key){
 frame(ctx,s,vec![Event::Key{key,physical_key:None,pressed:true,repeat:false,modifiers:Default::default()}]);
}
fn entries()->Vec<&'static str>{MENUS.iter().flat_map(|m|m.1.split('|')).filter(|a|*a!="-").collect()}

#[test]
#[allow(non_snake_case)]
fn 압축파일을_열고_하나를_고르면_모든_메뉴를_쓸_수_있다(){
 let mut s=opened(&["가.txt","나.txt"]);s.sel=Sel::from(["가.txt".to_owned()]);s.cfg.recent=vec!["C:\\a.zip".into()];
 let dead:Vec<_>=entries().into_iter().filter(|a|!s.enabled(a)).collect();assert!(dead.is_empty(),"항상 회색인 메뉴: {dead:?}");
}
#[test]
#[allow(non_snake_case)]
fn 같은_메뉴가_두_번_나오지_않는다(){
 let mut seen=Sel::new();let twice:Vec<_>=entries().into_iter().filter(|a|!seen.insert(a.to_string())).collect();
 assert!(twice.is_empty(),"중복: {twice:?}");
}
#[test]
#[allow(non_snake_case)]
fn 설정과_테마로_가는_길은_하나뿐이다(){
 let ctx=context();
 for a in entries(){assert!(a!="환경설정"&&!PREF.contains(&a)&&!a.contains("설정"),"메뉴에 또 있음: {a}");}
 let mut s=opened(&["가.txt"]);s.cfg.toolbar=false;s.cfg.toolbar_items=[false;10];frame(&ctx,&mut s,vec![]);
 let t=texts(&frame(&ctx,&mut s,vec![]));let n=|w:&str|t.iter().filter(|x|x.0==w).count();
 assert_eq!((n("환경설정"),n("설정"),n("테마")),(1,0,0),"도구 모음을 숨겨도 환경설정 단추 하나는 남아야 함");
 let p=t.iter().find(|x|x.0=="환경설정").unwrap().1;click(&ctx,&mut s,p,PointerButton::Primary);assert_eq!(s.dlg,"환경설정");
 for _ in 0..3{frame(&ctx,&mut s,vec![]);}
 let t:Vec<_>=texts(&frame(&ctx,&mut s,vec![])).into_iter().map(|x|x.0).collect();
 for w in PREF{assert!(t.iter().any(|x|x==w),"환경설정 안에 없음: {w}");}
 assert_eq!(t.iter().filter(|x|x.contains("테마")).count(),1);
 for w in ["왼쪽 폴더 트리","상태 표시줄","설명 영역","도구 모음 표시"]{assert!(!t.iter().any(|x|x==w),"보기 메뉴와 겹침: {w}");}
}
#[test]
#[allow(non_snake_case)]
fn 단축키는_메뉴나_도구에_있는_명령만_가리킨다(){
 for k in KEYS{assert!(entries().contains(&k.0)||TOOLS.contains(&k.0)||k.0=="환경설정"/*오른쪽 위 단추*/,"{}",k.0);}
}
#[test]
#[allow(non_snake_case)]
fn 다른_파일을_우클릭하면_그_파일만_고른다(){
 let ctx=context();let mut s=opened(&["가.txt","나.txt","다.txt"]);
 let p=at(&ctx,&mut s,"가.txt");click(&ctx,&mut s,p,PointerButton::Primary);assert_eq!(s.sel,Sel::from(["가.txt".to_owned()]));
 let p=at(&ctx,&mut s,"다.txt");click(&ctx,&mut s,p,PointerButton::Secondary);
 assert_eq!(s.sel,Sel::from(["다.txt".to_owned()]));assert!(s.enabled("이름 바꾸기"));
}
#[test]
#[allow(non_snake_case)]
fn 여러_개를_고른_뒤_그중_하나를_우클릭하면_선택이_유지된다(){
 let ctx=context();let mut s=opened(&["가.txt","나.txt","다.txt"]);let both=Sel::from(["가.txt".to_owned(),"나.txt".to_owned()]);
 s.sel=both.clone();let p=at(&ctx,&mut s,"나.txt");click(&ctx,&mut s,p,PointerButton::Secondary);assert_eq!(s.sel,both);
}
#[test]
#[allow(non_snake_case)]
fn 검색창에_입력하는_중에도_다음_찾기가_된다(){
 let ctx=context();let mut s=opened(&["가1.txt","나.txt","가2.txt"]);
 s.command(&ctx,"찾기");frame(&ctx,&mut s,vec![]);frame(&ctx,&mut s,vec![Event::Text("가".into())]);
 assert_eq!(s.query,"가");press(&ctx,&mut s,Key::F3);assert_eq!(s.sel,Sel::from(["가1.txt".to_owned()]));
 // 글자를 지우는 Delete는 파일 삭제로 이어지면 안 된다.
 press(&ctx,&mut s,Key::Delete);assert_eq!(s.dlg,"");
}
#[test]
#[allow(non_snake_case)]
fn 다음_찾기는_찾은_파일이_보이게_목록을_옮긴다(){
 let ctx=context();let names:Vec<_>=(0..300).map(|i|format!("f{i:03}.txt")).collect();
 let mut s=opened(&names.iter().map(|n|n.as_str()).collect::<Vec<_>>());
 frame(&ctx,&mut s,vec![]);s.sel=Sel::from(["f249.txt".to_owned()]);s.command(&ctx,"다음 찾기");
 // 스크롤은 부드럽게 움직이므로 충분히 돌린다.
 let mut o=frame(&ctx,&mut s,vec![]);for _ in 0..120{o=frame(&ctx,&mut s,vec![]);}
 assert!(texts(&o).iter().any(|(t,p)|t=="f250.txt"&&p.x<900.&&p.y>100.&&p.y<700.));
}
#[test]
#[allow(non_snake_case)]
fn 저장_이름은_확장자를_채우고_있는_파일은_번호를_붙인다(){
 let d=tempfile::tempdir().unwrap();let p=|n:&str|d.path().join(n);
 assert_eq!(save_as(p("보고서"),"zip"),p("보고서.zip"));
 assert_eq!(save_as(p("판 1.2"),"tar.gz"),p("판 1.2.tar.gz"));
 fs::write(p("보고서.zip"),b"x").unwrap();
 assert_eq!(save_as(p("보고서.zip"),"zip"),p("보고서 (2).zip"));
 assert_eq!(save_as(p("새 파일"),""),p("새 파일"));
}
#[test]
#[allow(non_snake_case)]
fn 일괄_풀기는_풀_위치가_채워진_채로_열린다(){
 let mut s=opened(&["가.txt"]);s.show_batch(vec!["D:\\받은 파일\\a.zip".into()]);
 assert_eq!((s.dlg,s.path.as_str()),("일괄 풀기","D:\\받은 파일"));
 s.cfg.dest="E:\\풀기".into();s.show_batch(vec!["D:\\받은 파일\\a.zip".into()]);assert_eq!(s.path,"E:\\풀기");
}
#[test]
#[allow(non_snake_case)]
fn 새_압축_창에는_자주_쓰는_설정만_보인다(){
 let ctx=context();let mut s=opened(&["가.txt"]);s.command(&ctx,"새 압축");s.pack.format=1;
 let show=|s:&mut Screen|{for _ in 0..3{frame(&ctx,s,vec![]);}texts(&frame(&ctx,s,vec![])).into_iter().map(|x|x.0).collect::<Vec<_>>()};
 let t=show(&mut s);let has=|t:&[String],w:&str|t.iter().any(|x|x.contains(w));
 for w in ["형식","압축 수준","나눠 담기","암호","각각 압축"]{assert!(has(&t,w),"없음: {w}");}
 for w in ["작업 목적","고급 설정","표본","솔리드","사전 MB","블록 MB","스레드","메모리"]{assert!(!has(&t,w),"남아 있음: {w}");}
 s.dlg="";s.command(&ctx,"압축 설정");s.edit.format=1;let t=show(&mut s);
 for w in ["솔리드","사전 MB","스레드","메모리","무결성"]{assert!(has(&t,w),"환경설정에 없음: {w}");}
}
fn fills(s:&Shape,out:&mut Vec<(Rect,Color32)>){match s{Shape::Rect(r)=>out.push((r.rect,r.fill)),Shape::Vec(v)=>for x in v{fills(x,out)},_=>()}}
/// 위쪽 메뉴를 마우스로 펼친다.
fn open_menu(ctx:&egui::Context,s:&mut Screen,name:&str){
 frame(ctx,s,vec![]);let o=frame(ctx,s,vec![]);
 let p=texts(&o).into_iter().find(|(t,p)|t==name&&p.y<50.).unwrap().1;click(ctx,s,p,PointerButton::Primary);
 for _ in 0..3{frame(ctx,s,vec![]);}
}
fn row(ctx:&egui::Context,s:&mut Screen,name:&str)->Pos2{
 let o=frame(ctx,s,vec![]);texts(&o).into_iter().rev().find(|(t,_)|t.trim()==name).unwrap_or_else(||panic!("메뉴에 없음: {name}")).1
}
#[test]
#[allow(non_snake_case)]
fn 메뉴에_마우스를_올리면_모든_항목이_강조된다(){
 let ctx=context();let mut s=opened(&["가.txt"]);s.sel=Sel::from(["가.txt".to_owned()]);s.cfg.recent=vec!["C:\\a.zip".into()];
 for (name,list) in MENUS{
  open_menu(&ctx,&mut s,name);
  for a in list.split('|').filter(|a|*a!="-"){
   let p=row(&ctx,&mut s,a);let mut o=frame(&ctx,&mut s,vec![Event::PointerMoved(p)]);for _ in 0..30{o=frame(&ctx,&mut s,vec![]);}
   let tint=look::palette(Settings::default().theme,&ctx).tint;let mut v=vec![];for x in &o.shapes{fills(&x.shape,&mut v)}
   assert!(v.iter().any(|(r,c)|*c==tint&&r.contains(p)&&r.height()<50.),"강조 없음: {name} > {a}");
  }
  frame(&ctx,&mut s,vec![Event::Key{key:Key::Escape,physical_key:None,pressed:true,repeat:false,modifiers:Default::default()}]);
  s.sel=Sel::from(["가.txt".to_owned()]);for _ in 0..3{frame(&ctx,&mut s,vec![]);}
 }
}
#[test]
#[allow(non_snake_case)]
fn 마우스로_고른_메뉴가_실행된다(){
 let ctx=context();
 for (menu,a) in [("파일","새 압축"),("도구","압축 형식 변환"),("도구","분할 압축")]{
  let mut s=opened(&["가.txt"]);open_menu(&ctx,&mut s,menu);let p=row(&ctx,&mut s,a);click(&ctx,&mut s,p,PointerButton::Primary);
  assert!(!s.dlg.is_empty(),"눌러도 창이 안 열림: {a}");for _ in 0..3{frame(&ctx,&mut s,vec![]);}
 }
 let mut s=opened(&["가.txt"]);open_menu(&ctx,&mut s,"편집");let p=row(&ctx,&mut s,"전체 선택");click(&ctx,&mut s,p,PointerButton::Primary);assert_eq!(s.sel.len(),1);
}
#[test]
#[allow(non_snake_case)]
fn 압축파일이_없을_때_변화가_없는_보기_메뉴는_회색이다(){
 let mut s=Screen{init:true,..Default::default()};s.cfg=Settings::default();
 for a in ["폴더 트리","압축파일 설명","이미지 미리보기","하위 파일 함께 보기"]{assert!(!s.enabled(a),"{a}");}
 for a in ["상태 표시줄","도구 모음","항상 위에 표시"]{assert!(s.enabled(a),"{a}");}
}
/// 실제 마우스처럼 왼쪽 버튼을 누르거나 놓는다.
fn left(ctx:&egui::Context,s:&mut Screen,pos:Pos2,pressed:bool){
 frame(ctx,s,vec![Event::PointerMoved(pos),Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Default::default()}]);
 for _ in 0..3{frame(ctx,s,vec![]);}
}
fn slide(ctx:&egui::Context,s:&mut Screen,pos:Pos2)->FullOutput{
 let mut o=frame(ctx,s,vec![Event::PointerMoved(pos)]);for _ in 0..20{o=frame(ctx,s,vec![]);}o
}
fn title(ctx:&egui::Context,s:&mut Screen,name:&str)->Pos2{
 frame(ctx,s,vec![]);let o=frame(ctx,s,vec![]);texts(&o).into_iter().find(|(t,p)|t==name&&p.y<50.).unwrap().1
}
fn lit(ctx:&egui::Context,o:&FullOutput,p:Pos2)->bool{
 let tint=look::palette(Settings::default().theme,ctx).tint;let mut v=vec![];for x in &o.shapes{fills(&x.shape,&mut v)}
 v.iter().any(|(r,c)|*c==tint&&r.contains(p)&&r.height()<50.)
}
fn shown(o:&FullOutput,name:&str)->bool{texts(o).iter().any(|(t,_)|t.trim()==name)}
#[test]
#[allow(non_snake_case)]
fn 누른_채_옆_메뉴로_옮기고_항목에서_놓으면_선택된다(){
 let ctx=context();let mut s=opened(&["가.txt"]);
 let p=title(&ctx,&mut s,"파일");left(&ctx,&mut s,p,true);
 assert!(shown(&frame(&ctx,&mut s,vec![]),"다른 이름으로 저장"),"누르면 바로 펼쳐져야 함");
 let p=title(&ctx,&mut s,"도구");let o=slide(&ctx,&mut s,p);
 assert!(shown(&o,"분할 압축")&&!shown(&o,"다른 이름으로 저장"),"누른 채 옮기면 옆 메뉴가 펼쳐져야 함");
 for a in ["압축파일 검사","분할 압축"]{let p=row(&ctx,&mut s,a);let o=slide(&ctx,&mut s,p);assert!(lit(&ctx,&o,p),"누른 채 강조 없음: {a}");}
 let p=row(&ctx,&mut s,"분할 압축");left(&ctx,&mut s,p,false);assert_eq!((s.dlg,s.pack.split),("새 압축",100));
}
#[test]
#[allow(non_snake_case)]
fn 펼친_메뉴에서_누른_채_움직이면_놓은_항목이_선택된다(){
 let ctx=context();let mut s=opened(&["가.txt"]);
 // 제목을 짧게 누르면 펼친 채로 남는다.
 let p=title(&ctx,&mut s,"도구");left(&ctx,&mut s,p,true);left(&ctx,&mut s,p,false);
 let from=row(&ctx,&mut s,"압축파일 검사");left(&ctx,&mut s,from,true);assert_eq!(s.dlg,"");
 let to=row(&ctx,&mut s,"분할 압축");let o=slide(&ctx,&mut s,to);assert!(lit(&ctx,&o,to)&&!lit(&ctx,&o,from));
 left(&ctx,&mut s,to,false);assert_eq!((s.dlg,s.pack.split),("새 압축",100));
}
#[test]
#[allow(non_snake_case)]
fn 메뉴_밖에서_놓으면_아무것도_고르지_않고_닫힌다(){
 let ctx=context();let mut s=opened(&["가.txt"]);
 let p=title(&ctx,&mut s,"파일");left(&ctx,&mut s,p,true);let out=pos2(700.,600.);slide(&ctx,&mut s,out);left(&ctx,&mut s,out,false);
 assert!(!shown(&frame(&ctx,&mut s,vec![]),"다른 이름으로 저장"));assert_eq!(s.dlg,"");
 // 메뉴를 닫은 뒤에는 목록을 평소처럼 누를 수 있다.
 let p=at(&ctx,&mut s,"가.txt");left(&ctx,&mut s,p,true);left(&ctx,&mut s,p,false);assert_eq!(s.sel.len(),1);
 // 제목을 다시 누르면 닫힌다.
 let p=title(&ctx,&mut s,"파일");for _ in 0..2{left(&ctx,&mut s,p,true);left(&ctx,&mut s,p,false);}
 assert!(!shown(&frame(&ctx,&mut s,vec![]),"다른 이름으로 저장"));
}
/// 글자를 찾아 누른다. 위치에 상관없이 찾으므로 작은 작업창에서도 쓴다.
pub(super) fn tap(ctx:&egui::Context,s:&mut Screen,text:&str){
 wait(ctx,s,3);let o=frame(ctx,s,vec![]);
 let p=texts(&o).into_iter().find(|(t,_)|t==text).unwrap_or_else(||panic!("화면에 없음: {text}")).1;click(ctx,s,p,PointerButton::Primary);
}
pub(super) fn wait(ctx:&egui::Context,s:&mut Screen,n:usize){for _ in 0..n{frame(ctx,s,vec![]);std::thread::sleep(Duration::from_millis(5));}}
fn light(c:Color32)->f32{let f=|v:u8|{let v=v as f32/255.;if v<=0.03928{v/12.92}else{((v+0.055)/1.055).powf(2.4)}};0.2126*f(c.r())+0.7152*f(c.g())+0.0722*f(c.b())}
fn contrast(a:Color32,b:Color32)->f32{let(a,b)=(light(a),light(b));(a.max(b)+0.05)/(a.min(b)+0.05)}
#[test]
#[allow(non_snake_case)]
fn 모든_테마에서_글자가_바탕과_구별된다(){
 let ctx=context();
 for id in 0..7{let p=look::palette(id,&ctx);
  for (name,a,b,least) in [("본문",p.ink,p.surface,7.),("흐린 글자",p.dim,p.surface,5.),("위쪽 줄",p.on,p.deep,6.5),("옆 칸의 흐린 글자",p.dim,p.panel,4.5),("고른 줄",p.ink,p.tint,7.),("고른 줄의 흐린 글자",p.dim,p.tint,4.5),("고른 폴더",Color32::WHITE,p.picked(),4.5),("강조",p.accent,p.surface,4.5),("주요 단추",Color32::WHITE,p.primary,4.5)]{
   let c=contrast(a,b);assert!(c>=least,"테마 {id} {name}: {c:.2}");}
 }
}
#[test]
#[allow(non_snake_case)]
fn 모든_테마와_좁은_창에서_큰_아이콘_줄이_다_보인다(){
 let ctx=context();
 for id in 0..7{for w in [780.,1200.]{
  let mut s=opened(&["가.txt","나.png"]);s.cfg.theme=id;
  let mut out=None;for _ in 0..3{out=Some(ctx.run(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(w,600.))),..Default::default()},|c|s.draw(c)));}
  let t=texts(&out.unwrap());
  for a in ["새 압축","열기","압축 풀기","자동 풀기","선택 풀기","파일 추가","파일 삭제","환경설정"]{
   let p=t.iter().find(|x|x.0==a).unwrap_or_else(||panic!("테마 {id} 폭 {w}: {a} 없음")).1;
   assert!(p.x>=0.&&p.x<w-20.,"테마 {id} 폭 {w}: {a}이(가) 창 밖 {p:?}");}
 }}
}
#[test]
#[allow(non_snake_case)]
fn 예전_기본_설정만_새_모습으로_바꾼다(){
 let d=tempfile::tempdir().unwrap();let p=d.path().join("s.json");
 let load=|t:&str|{fs::write(&p,t).unwrap();let s=Settings::load_at(&p);(s.theme,s.font,s.right,s.flow)};
 assert_eq!(load(r#"{"flow":1,"theme":1,"font":13.0,"right":true}"#),(6,14.,false,2),"예전 기본값");
 assert_eq!(load(r#"{"flow":1,"theme":2,"font":16.0,"right":true}"#),(2,16.,false,2),"직접 고른 테마와 글자 크기는 그대로");
 assert_eq!(load(r#"{"flow":2,"theme":1,"font":13.0,"right":true}"#),(1,13.,true,2),"새 버전에서 고른 값은 그대로");
}

fn over(top:Color32,under:Color32)->Color32{let k=1.-top.a()as f32/255.;let f=|a:u8,b:u8|(a as f32+b as f32*k).min(255.)as u8;Color32::from_rgb(f(top.r(),under.r()),f(top.g(),under.g()),f(top.b(),under.b()))}
/// 그려진 순서대로 바탕과 글자를 모아, 바탕과 잘 구별되지 않는 글자를 찾는다. 다른 창에 가려진 글자는 뺀다.
fn faint(o:&FullOutput,least:f32)->Vec<String>{
 enum Mark{Fill(Rect,Color32),Text(String,Rect,Color32)}
 fn flat(s:&Shape,clip:Rect,out:&mut Vec<Mark>){match s{
  Shape::Vec(v)=>for x in v{flat(x,clip,out)},
  Shape::Rect(r)=>out.push(Mark::Fill(r.rect.intersect(clip),r.fill)),
  Shape::Circle(c)=>out.push(Mark::Fill(Rect::from_center_size(c.center,Vec2::splat(c.radius*1.4)).intersect(clip),c.fill)),
  Shape::Text(t)=>{let r=t.visual_bounding_rect();if clip.contains(r.center())&&!t.galley.text().trim().is_empty(){
   for s in &t.galley.job.sections{let c=t.override_text_color.unwrap_or(if s.format.color==Color32::PLACEHOLDER{t.fallback_color}else{s.format.color});
    out.push(Mark::Text(t.galley.text().into(),r,c.gamma_multiply(t.opacity_factor)));}}}
  _=>()}}
 let mut m=vec![];for s in &o.shapes{flat(&s.shape,s.clip_rect,&mut m);}
 let mut bad=vec![];
 for (i,x) in m.iter().enumerate(){let Mark::Text(name,r,c)=x else{continue};let at=r.center();
  if m[i+1..].iter().any(|y|matches!(y,Mark::Fill(b,f) if f.a()==255&&b.contains(at))){continue}
  let back=m[..i].iter().fold(Color32::BLACK,|b,y|match y{Mark::Fill(q,f) if q.contains(at)=>over(*f,b),_=>b});
  let v=contrast(over(*c,back),back);if v<least{bad.push(format!("{name} {v:.1} (글자 {c:?} 바탕 {back:?})"));}}
 bad
}
#[test]
#[allow(non_snake_case)]
fn 모든_테마의_모든_화면에서_글자가_보인다(){
 let mut bad=vec![];let mut clock=0.;
 for id in 0..7{for dark in [false,true]{if dark&&id!=0{continue}
  let ctx=context();
  let mut see=|name:String,s:&mut Screen,at:Option<Pos2>,least:f32|{
   let mut o=None;for _ in 0..4{clock+=1.;let mut raw=RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(1200.,740.))),time:Some(clock),system_theme:Some(if dark{Theme::Dark}else{Theme::Light}),..Default::default()};
    if let Some(p)=at{raw.events.push(Event::PointerMoved(p));}o=Some(ctx.run(raw,|c|s.draw(c)));}
   for b in faint(&o.unwrap(),least){bad.push(format!("테마 {id}{} {name}: {b}",if dark{" 어둡게"}else{""}));}};
  let new=||{let mut s=opened(&["가.txt","나.png","사진/다.jpg"]);s.cfg.theme=id;s.cfg.right=true;s};
  let mut s=new();s.sel=Sel::from(["가.txt".to_string()]);
  // 못 쓰는 단추는 일부러 흐리게 그리므로, 모든 단추를 쓸 수 있게 해 놓고 본다.
  see("목록".into(),&mut s,None,4.5);for y in [60.,100.,180.,240.,275.,310.]{see(format!("올림 {y}"),&mut s,Some(pos2(330.,y)),4.5);see(format!("옆 올림 {y}"),&mut s,Some(pos2(60.,y)),4.5);}
  s.sel.clear();see("아무것도 안 고름".into(),&mut s,None,2.8);
  let mut s=Screen{init:true,..Default::default()};s.cfg=Settings::default();s.cfg.theme=id;see("첫 화면".into(),&mut s,None,2.8);
  for page in 0..PREF.len(){let mut s=new();s.sel=Sel::from(["가.txt".to_string()]);s.edit=s.cfg.clone();s.dlg="환경설정";s.page=page;see(format!("환경설정 {}",PREF[page]),&mut s,None,if PREF[page]=="테마"{4.5}else{2.1});}
  for d in ["새 압축","압축 풀기","파일 추가","이름 바꾸기","압축 형식 변환","분할 압축","일괄 풀기"]{let mut s=new();s.sel=Sel::from(["가.txt".to_string()]);s.command(&ctx,d);see(d.into(),&mut s,None,2.1);}
  let mut s=new();s.msg="작업을 마치지 못했습니다.".into();see("알림".into(),&mut s,None,2.1);
 }}
 bad.sort();bad.dedup();assert!(bad.is_empty(),"{}개\n{}",bad.len(),bad.join("\n"));
}
#[test]
#[allow(non_snake_case)]
fn 테마끼리_위쪽_줄과_옆_칸이_뚜렷하게_다르다(){
 let ctx=context();let p:Vec<_>=(0..7).map(|i|look::palette(i,&ctx)).collect();
 let far=|a:Color32,b:Color32|(0..3).map(|i|(a[i]as f32-b[i]as f32).powi(2)).sum::<f32>().sqrt();
 for a in 0..7{for b in 0..a{let d=far(p[a].deep,p[b].deep);assert!(d>=40.,"{a}, {b}의 위쪽 줄이 비슷함: {d:.0}");}}
}
#[test]
#[allow(non_snake_case)]
fn 테마를_고르는_동안_뒤쪽은_눌리지_않는다(){
 let ctx=context();let mut s=opened(&["가.txt","나.png"]);let p=at(&ctx,&mut s,"가.txt");
 s.edit=s.cfg.clone();s.dlg="환경설정";s.page=PREF.iter().position(|t|*t=="테마").unwrap();
 for _ in 0..3{frame(&ctx,&mut s,vec![]);}
 let back=pos2(60.,p.y.min(700.));for q in [back,pos2(1150.,400.),pos2(55.,90.),pos2(900.,600.)]{click(&ctx,&mut s,q,PointerButton::Primary);frame(&ctx,&mut s,vec![]);}
 assert!(s.sel.is_empty()&&s.dlg=="환경설정"&&s.folder.is_empty());
 tap(&ctx,&mut s,"블랙");assert_eq!(s.edit.theme,2);
 tap(&ctx,&mut s,"취소");assert_eq!((s.dlg,s.cfg.theme),("",6));
}
