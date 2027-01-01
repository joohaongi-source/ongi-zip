//! 우클릭 작업용 작은 작업창. 큰 화면 없이 진행 막대와 옵션만 보여 주고, 물을 것이 있으면 같은 창에서 묻는다.
use super::*;
use crate::flow::Work;

/// 환경설정은 내용이 많아 이 크기로 넓혔다가, 닫으면 원래 크기로 돌아온다.
const SETTINGS:Vec2=vec2(760.,560.);

/// 글자를 키운 사람도 옵션이 한 줄에 들어가도록 글자 크기에 맞춰 넓힌다.
pub fn width(cfg:&Settings)->f32{(570.*cfg.font/13.).round()}
pub fn first_size(cfg:&Settings)->Vec2{vec2(width(cfg),215.)}

fn clock(seconds:u64)->String{
 if seconds>=3600{format!("{}:{:02}:{:02}",seconds/3600,seconds/60%60,seconds%60)}else{format!("{:02}:{:02}",seconds/60,seconds%60)}
}
fn part(done:u64,total:u64)->f32{if total==0{0.}else{(done as f32/total as f32).min(1.)}}
/// 왼쪽에 이름과 퍼센트, 오른쪽에 보조 글, 아래에 막대.
fn bar(ui:&mut Ui,colors:look::Palette,name:&str,value:Option<f32>,side:&str){
 ui.horizontal(|ui|{
  ui.label(match value{Some(v)=>format!("{name}   {:.0}%",(v*100.).floor()),None=>name.to_owned()});
  ui.with_layout(Layout::right_to_left(Align::Center),|ui|ui.label(side));
 });
 // 기본 막대는 바탕색과 비슷해 잘 보이지 않으므로 테마의 강조색으로 직접 그린다.
 let (all,_)=ui.allocate_exact_size(vec2(ui.available_width(),18.),Sense::hover());let p=ui.painter();
 p.rect(all,4.,colors.panel,Stroke::new(1.0_f32,colors.line),StrokeKind::Inside);
 let done=Rect::from_min_size(all.min,vec2(all.width()*value.unwrap_or(0.),all.height()));
 p.with_clip_rect(done.intersect(ui.clip_rect())).rect_filled(all,4.,colors.primary);
}

impl Screen{
 /// 창이 뜰 때 옵션을 환경설정 값에서 가져온다.
 pub(super) fn small_start(&mut self){
  self.after=match self.small{Some(Work::Pack)=>self.cfg.open_pack,Some(Work::Unpack)=>self.cfg.open,_=>false};
 }
 /// 작업창에서 바꾼 옵션 하나를 환경설정에 남긴다. 다른 창이 그사이 저장한 설정은 건드리지 않는다.
 fn remember(&mut self,set:impl Fn(&mut Settings)){
  set(&mut self.cfg);let mut disk=Settings::load();set(&mut disk);
  if let Err(e)=disk.save(){self.msg=format!("설정 저장 실패 · {e}");}
 }
 /// 끝난 뒤의 옵션과 환경설정 단추. 진행 중과 완료 뒤에 같은 자리에 나온다.
 fn small_options(&mut self,ui:&mut Ui,ctx:&egui::Context){
  let work=self.small.unwrap_or(Work::Test);
  if work!=Work::Test{
   if self.ended.is_none()&&ui.checkbox(&mut self.after,"끝나면 폴더 열기").changed(){
    let v=self.after;self.remember(|s|if work==Work::Pack{s.open_pack=v}else{s.open=v});
   }
   let mut auto=if work==Work::Pack{self.cfg.close_pack}else{self.cfg.close_unpack};
   if ui.checkbox(&mut auto,"끝나면 자동으로 닫기").changed(){
    self.remember(|s|if work==Work::Pack{s.close_pack=auto}else{s.close_unpack=auto});
   }
  }
  let colors=self.colors(ctx);
  if look::tool(ui,colors,9,"환경설정",true,true).on_hover_text("환경설정").clicked(){
   self.page=match work{Work::Pack=>3,Work::Unpack=>4,Work::Test=>0};self.edit=self.cfg.clone();self.dlg="환경설정";
  }
 }
 fn small_progress(&mut self,ui:&mut Ui,ctx:&egui::Context){
  let Some((job,elapsed))=self.task.as_ref().map(|t|(t.j.clone(),t.start.elapsed()))else{return};
  let mut toggle=false;let mut stop=false;let paused;let colors=self.colors(ctx);
  {
   let p=job.lock().unwrap();paused=p.pause;
   let title=if p.cancel{"취소하는 중"}else if p.title.is_empty(){"준비하는 중"}else{&p.title};
   ui.horizontal(|ui|{
    ui.label(RichText::new(title).font(look::bold(16.)));
    if p.pause{ui.label("일시정지됨");}
   });
   let speed=(p.done as f64/elapsed.as_secs_f64().max(0.001))as u64;
   let left=if p.total>p.done&&speed>0&&!p.pause{format!("   ·   남은 시간 {}",clock((p.total-p.done)/speed))}else{String::new()};
   bar(ui,colors,"전체",p.part(),&format!("경과 {}{left}",clock(elapsed.as_secs())));
   let count=if p.count>0&&p.total==0{format!("{} / {}개",p.n,p.count)}else if p.count>0{format!("{} / {}개   ·   {} / {}",p.n,p.count,human(p.done),human(p.total))}else{String::new()};
   bar(ui,colors,"현재 파일",(p.size>0).then(||part(p.current,p.size)),&count);
   // 파일 이름이 비어도 줄 높이를 지켜 창 크기가 흔들리지 않게 한다.
   let name=if p.file.is_empty(){" "}else{&p.file};
   ui.add(Label::new(name).truncate());
   if self.small==Some(Work::Unpack){ui.add(Label::new(if p.detail.is_empty(){" "}else{&p.detail}).truncate());}
  }
  ui.separator();
  ui.horizontal(|ui|{
   self.small_options(ui,ctx);
   ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
    stop=ui.button("취소").clicked();toggle=ui.button(if paused{"계속"}else{"일시정지"}).clicked();
   });
  });
  if toggle||stop{let mut p=job.lock().unwrap();if stop{p.cancel=true;p.pause=false}else{p.pause=!p.pause}}
 }
 fn small_ended(&mut self,ui:&mut Ui,ctx:&egui::Context){
  let colors=self.colors(ctx);let Some(e)=&self.ended else{return};let folder=e.folder.clone();
  ui.label(RichText::new(&e.title).font(look::bold(16.)));
  bar(ui,colors,"전체",Some(1.),"");
  ui.add(Label::new(&e.detail).truncate());
  ui.add(Label::new(folder.display().to_string()).truncate());
  ui.separator();let mut close=false;
  ui.horizontal(|ui|{
   if ui.button("폴더 열기").clicked(){open_folder(&folder);}
   self.small_options(ui,ctx);
   ui.with_layout(Layout::right_to_left(Align::Center),|ui|close=look::primary(ui,colors,"닫기",77.,29.).clicked());
  });
  if close||self.dlg=="작업 완료"&&ui.input(|i|i.key_pressed(Key::Enter)){self.dismiss(ctx);}
 }
 fn small_title(&self)->String{
  let what=match self.small{Some(Work::Pack)=>"압축하기",Some(Work::Unpack)=>"압축 풀기",_=>"압축파일 검사"};
  if self.ended.is_some(){return format!("완료 · {what} - ONGI ZIP")}
  let Some(t)=&self.task else{return format!("{what} - ONGI ZIP")};let p=t.j.lock().unwrap();
  if p.title=="마무리하는 중"{format!("마무리하는 중 · {what} - ONGI ZIP")}else if let Some(v)=p.part(){format!("{:.0}% {what} - ONGI ZIP",(v*100.).floor())}else{format!("{what} - ONGI ZIP")}
 }
 /// 작은 작업창의 한 화면. 할 일도 물을 것도 없으면 프로그램을 끝낸다.
 pub(super) fn small_draw(&mut self,ctx:&egui::Context){
  let setting=self.dlg=="환경설정";
  if ctx.input(|i|i.viewport().close_requested()){
   if setting{ctx.send_viewport_cmd(ViewportCommand::CancelClose);self.dlg="";}
   else if let Some(t)=&self.task{ctx.send_viewport_cmd(ViewportCommand::CancelClose);let mut p=t.j.lock().unwrap();p.cancel=true;p.pause=false;}
  }
  if ctx.input(|i|i.key_pressed(Key::Escape)){
   if setting{self.dlg="";}else if self.task.is_none(){if !self.msg.is_empty(){self.msg.clear()}else{self.dismiss(ctx)}}
  }
  // 환경설정을 닫으면 보던 완료 화면으로 돌아온다.
  if self.dlg.is_empty()&&self.ended.is_some(){self.dlg="작업 완료";}
  let title=self.small_title();if self.title!=title{self.title=title.clone();ctx.send_viewport_cmd(ViewportCommand::Title(title));}
  if self.task.is_none()&&self.dlg.is_empty()&&self.msg.is_empty(){ctx.send_viewport_cmd(ViewportCommand::Close);return}
  let setting=self.dlg=="환경설정";let wide=if setting{SETTINGS.x.max(width(&self.cfg))}else{width(&self.cfg)};
  let margin=14.;
  let tall=CentralPanel::default().frame(Frame::new().fill(self.colors(ctx).surface).inner_margin(Margin::same(margin as i8))).show(ctx,|ui|{
   ui.vertical(|ui|{
    ui.set_width((wide-2.*margin).min(ui.available_width()));
    if setting{self.settings(ui,ctx)}
    else if self.task.is_some(){self.small_progress(ui,ctx)}
    else if !self.msg.is_empty(){self.message(ui,ctx)}
    else if self.dlg=="작업 완료"{self.small_ended(ui,ctx)}
    else{ui.label(RichText::new(self.dlg).font(look::bold(16.)));self.dialog(ui,ctx,self.dlg)}
   }).response.rect.height()
  }).inner;
  let size=if setting{vec2(wide,SETTINGS.y)}else{vec2(wide,(tall+2.*margin).ceil().max(150.))};
  if (size-self.fit).abs().max_elem()>1.{
   let from=ctx.input(|i|i.viewport().outer_rect);self.fit=size;
   ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
   // 넓히느라 옮겼으면 처음 자리를 기억해 두었다가, 작아질 때 되돌린다.
   if let Some(r)=from{
    let to=if setting{let p=beside(r,size,ctx.pixels_per_point());self.home=p.map(|_|r.min);p}
     else{self.home.take().or_else(||beside(r,size,ctx.pixels_per_point()))};
    if let Some(p)=to{ctx.send_viewport_cmd(ViewportCommand::OuterPosition(p));}
   }
   ctx.request_repaint();
  }
 }
}
/// 창을 키웠을 때 화면 밖으로 나가면 안쪽으로 옮길 자리. 그대로 두어도 되면 None.
#[cfg(windows)]
fn beside(old:Rect,size:Vec2,scale:f32)->Option<Pos2>{
 use windows_sys::Win32::{Foundation::POINT,Graphics::Gdi::*};
 let c=old.center();let mut m:MONITORINFO=unsafe{std::mem::zeroed()};m.cbSize=std::mem::size_of::<MONITORINFO>()as u32;
 let ok=unsafe{GetMonitorInfoW(MonitorFromPoint(POINT{x:(c.x*scale)as i32,y:(c.y*scale)as i32},MONITOR_DEFAULTTONEAREST),&mut m)};
 if ok==0{return None}
 let w=m.rcWork;let at=|x:i32,y:i32|pos2(x as f32/scale,y as f32/scale);
 inside(old.min,size+vec2(18.,42.),Rect::from_min_max(at(w.left,w.top),at(w.right,w.bottom)))
}
#[cfg(not(windows))]
fn beside(_:Rect,_:Vec2,_:f32)->Option<Pos2>{None}
fn inside(at:Pos2,size:Vec2,work:Rect)->Option<Pos2>{
 let p=pos2(at.x.min(work.right()-size.x).max(work.left()),at.y.min(work.bottom()-size.y).max(work.top()));
 ((p-at).length()>1.).then_some(p)
}

#[cfg(test)]
mod tests{
 use super::*;
 #[test]#[allow(non_snake_case)]
 fn 커진_창은_화면_안으로_옮긴다(){
  let work=Rect::from_min_max(pos2(0.,0.),pos2(1366.,728.));
  assert_eq!(inside(pos2(300.,100.),vec2(760.,590.),work),None);
  assert_eq!(inside(pos2(900.,400.),vec2(760.,590.),work),Some(pos2(606.,138.)));
  assert_eq!(inside(pos2(-50.,-9.),vec2(760.,590.),work),Some(pos2(0.,0.)));
 }
 #[test]fn clock_reads_like_a_clock(){assert_eq!((clock(5),clock(65),clock(3661)),("00:05".into(),"01:05".into(),"1:01:01".into()));}
}
