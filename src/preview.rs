use eframe::egui::{self,*};
use crate::engine::*;
use crate::appearance as look;
use crate::flow;
use crate::{open_item,drag_out,reveal};
use crate::password::{self,Ask};
use std::{path::{Path,PathBuf},sync::{Arc,Mutex,atomic::{AtomicBool,Ordering},mpsc},collections::{BTreeSet},time::{Instant,Duration},process::Command,fs,io::Read};
use anyhow::{Result,ensure};
use rfd::FileDialog;
#[path="small.rs"]
pub mod small;
const TOOLS:[&str;10]=["새 압축","열기","압축 풀기","자동 풀기","선택 풀기","파일 추가","파일 삭제","압축파일 검사","찾기","환경설정"];
// 설정 창은 오른쪽 위 ‘환경설정’ 단추와 F5로만 연다. 메뉴에 다시 넣지 않는다.
const MENUS:[(&str,&str);6]=[
 ("파일","열기|최근 파일|새 압축|압축파일 닫기|다른 이름으로 저장|저장 폴더 열기|-|압축 풀기|여기 풀기|자동 풀기|이름 폴더에 풀기|-|새 창|종료"),
 ("편집","이름 바꾸기|파일 추가|파일 삭제|압축파일 설명 편집|-|파일 경로 복사|전체 선택|선택 반전"),
 ("찾기","찾기|다음 찾기|확장자별 검색|크기별 검색|날짜별 검색"),
 ("보기","폴더 트리|압축파일 설명|이미지 미리보기|상태 표시줄|도구 모음|하위 파일 함께 보기|항상 위에 표시"),
 ("도구","압축파일 검사|압축 형식 변환|분할 압축|분할 파일 합치기|일괄 풀기|압축 성능 테스트|파일 해시값 확인"),
 ("도움말","프로그램 정보|사용 설명서|단축키 안내|설치 폴더 열기|오픈소스 라이선스")];
const PREF:[&str;7]=["보기 설정","파일 연결","탐색기 메뉴","압축 설정","압축 풀기 설정","보안 설정","테마"];
const KEYS:&[(&str,Key,bool,bool,&str)]=&[
 ("열기",Key::O,true,false,"Ctrl+O"),("새 압축",Key::N,true,false,"Ctrl+N"),("새 창",Key::N,true,true,"Ctrl+Shift+N"),("압축파일 검사",Key::T,true,false,"Ctrl+T"),("압축 풀기",Key::E,true,false,"Ctrl+E"),("종료",Key::W,true,false,"Ctrl+W"),("찾기",Key::F,true,false,"Ctrl+F"),("다음 찾기",Key::F3,false,false,"F3"),("압축파일 닫기",Key::F4,false,false,"F4"),("환경설정",Key::F5,false,false,"F5"),("폴더 트리",Key::F7,false,false,"F7"),("압축파일 설명",Key::F8,false,false,"F8"),("파일 추가",Key::Insert,false,false,"Insert"),("파일 삭제",Key::Delete,false,false,"Delete"),("이름 바꾸기",Key::F2,false,false,"F2"),("프로그램 정보",Key::F1,false,false,"F1"),("전체 선택",Key::A,true,false,"Ctrl+A"),("압축파일 설명 편집",Key::M,true,true,"Ctrl+Shift+M")];
const DUPS:[&str;3]=["둘 다 보관","건너뛰기","백업 후 덮어쓰기"];
const ENC:[&str;5]=["자동 · UTF-8 / CP949","한국어 CP949","일본어 Shift-JIS","중국어 GBK","ZIP 기본 해석"];
type Sel=BTreeSet<String>;
enum Done{Viewed,Ready,Each(PathBuf),Risk(Plan,Vec<String>),Opened(List,String),Message(String),Packed(PathBuf,String,String),Extracted(PathBuf,Vec<PathBuf>,String),Image(String,ColorImage)}
/// 암호를 받은 뒤 같은 작업을 다시 실행하기 위해 보관한다. skip은 암호가 걸린 묶음을 빼고 끝내라는 표시다.
struct Retry{path:PathBuf,note:String,pw:String,asked:bool,focus:bool,skip:Option<Arc<AtomicBool>>,work:Arc<dyn Fn(&Job,&str)->Result<Done>+Send+Sync>}
/// 자동 닫기를 껐을 때 남는 완료 창의 내용. quit이면 창을 닫을 때 프로그램도 끝낸다.
#[derive(Default)]
struct Ended{title:String,detail:String,folder:PathBuf,pack:bool,quit:bool,auto:bool}
struct Task{rx:mpsc::Receiver<Result<Done>>,j:Job,start:Instant,hidden:bool}
// 목록 순서를 정하는 조건. 하나라도 바뀔 때만 목록을 다시 만듭니다.
type RowKey=(Arc<List>,String,String,usize,bool,usize,bool);
#[derive(Default)]
pub struct Screen{
 cfg:Settings,edit:Settings,pack:Settings,init:bool,list:Option<Arc<List>>,folder:String,sel:Sel,tree:Sel,query:String,filter:usize,focus:bool,
 dlg:&'static str,msg:String,page:usize,task:Option<Task>,paths:Vec<PathBuf>,path:String,pass:String,key:String,mode:usize,collision:usize,after:bool,individual:bool,
 texture:Option<(String,TextureHandle)>,pending:Option<Retry>,back:&'static str,action:String,sort:usize,reverse:bool,multi:Vec<PathBuf>,last:Option<PathBuf>,title:String,shelf:Option<Arc<open_item::Shelf>>,
 /// 끌기 시작 신호, 끌기가 끝난 자리, 끌기 전에 확인을 받는 중인지, 확인받은 실행 파일.
 pub tug:bool,let_go:Option<Pos2>,asking:bool,cleared:Sel,ended:Option<Ended>,shown:std::cell::RefCell<Option<(RowKey,Arc<Vec<Item>>)>>,
 pub launch:Option<(String,Vec<PathBuf>)>,note:String,risk:Vec<String>,plan:Option<Plan>,oneshot:bool,jump:Option<usize>,
 /// 메뉴 제목과 펼친 목록의 위치, 그리고 메뉴에서 왼쪽 버튼을 누르고 있는지.
 /// Shift로 여러 개를 고를 때의 시작 항목. 그리고 마지막으로 푼 결과와 그때의 안내문.
 mark:Option<String>,auto_at:Option<(Arc<List>,String,usize,String)>,found:Option<(String,PathBuf,Vec<PathBuf>)>,
 bars:Vec<Rect>,drop:Option<Rect>,holding:bool,shut:bool,
 /// 우클릭으로 실행돼 작은 작업창만 띄울 때의 작업과 마지막으로 맞춘 창 크기.
 pub small:Option<flow::Work>,fit:Vec2,home:Option<Pos2>,fresh:bool,
 /// 창보다 먼저 시작한 작업이 끝났을 때 깨울 화면.
 wake:Arc<std::sync::OnceLock<egui::Context>>,
}
/// 지금 속도라면 창을 띄우기 전에 끝날 작업인지. 사람이 기다림을 느끼기 전인 0.45초까지만 본다.
fn soon(p:&Progress,spent:Duration)->bool{
 const START:Duration=Duration::from_millis(60);const LAST:Duration=Duration::from_millis(450);
 spent<START||spent<LAST&&!p.pause&&(matches!(p.title.as_str(),"마무리하는 중"|"무결성 검사"|"목록 읽기"|"받는 곳 확인하는 중")||p.title=="대상 분석"&&spent<START*2||p.total>0&&p.done as f64/p.total as f64>=spent.as_secs_f64()/LAST.as_secs_f64())
}
fn choose(ui:&mut Ui,id:&str,value:&mut usize,labels:&[&str]){
 *value=(*value).min(labels.len()-1);
 ComboBox::from_id_salt(id).selected_text(labels[*value]).width(164.).show_ui(ui,|ui|{for (i,t) in labels.iter().enumerate(){ui.selectable_value(value,i,*t);}});
}
fn field(ui:&mut Ui,s:&str,v:&mut String){ui.horizontal(|ui|{ui.label(s);ui.add(TextEdit::singleline(v).desired_width(ui.available_width()));});}
fn open_folder(p:&Path){if p.is_dir(){let _=Command::new("explorer.exe").arg(p).spawn();}}
/// 결과를 탐색기로 연다. 파일 하나면 그 파일을 고른 채로 연다.
fn open_found(home:&Path,found:&[PathBuf]){
 use std::os::windows::process::CommandExt;
 match found{[one] if one.is_file()=>{let _=Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"",one.display())).spawn();},_=>open_folder(home)}
}
fn dialog()->FileDialog{FileDialog::new().add_filter("압축파일",OPEN).add_filter("모든 파일",&["*"])}
fn short(n:&str)->&str{n.rsplit('/').next().unwrap_or(n)}
/// 저장 창에서 고른 이름에 확장자를 채우고, 이미 있는 이름이면 번호를 붙인다.
fn save_as(p:PathBuf,k:&str)->PathBuf{
 let p=if k.is_empty()||kind(&p)==k{p}else{p.with_file_name(format!("{}.{k}",leaf(&p)))};flow::free_path(&p)
}
fn above(n:&str)->&str{n.rsplit_once('/').map_or("",|x|x.0)}
fn image_file(n:&str)->bool{matches_ext(n,"jpg jpeg png bmp gif webp")}
fn icon(ui:&mut Ui,id:usize,color:Color32){
 let (r,_)=ui.allocate_exact_size(vec2(24.,24.),Sense::hover());let p=ui.painter();let at=|x,y|r.min+vec2(x,y);let stroke=Stroke::new(1.7_f32,color);
 let line=|x,y,u,v|{p.line_segment([at(x,y),at(u,v)],stroke);};
 let boxx=|x,y,w,h|{p.rect_stroke(Rect::from_min_size(at(x,y),vec2(w,h)),2.,stroke,StrokeKind::Middle);};
 match id{
 1|10=>{p.rect_filled(Rect::from_min_max(at(1.,4.),at(11.,10.)),2.,Color32::from_rgb(206,138,26));p.rect_filled(Rect::from_min_max(at(1.,7.),at(23.,21.)),2.,Color32::from_rgb(235,179,53));line(3.,10.,21.,10.);}
 2|3|4=>{line(3.,15.,3.,21.);line(3.,21.,21.,21.);line(21.,21.,21.,15.);line(12.,2.,12.,16.);line(7.,11.,12.,16.);line(17.,11.,12.,16.);if id==3{line(2.,5.,7.,5.);line(4.5,2.5,4.5,7.5);}if id==4{boxx(1.,2.,6.,6.);}}
 6=>{line(3.,6.,21.,6.);boxx(6.,6.,12.,15.);line(9.,3.,15.,3.);line(10.,10.,10.,17.);line(14.,10.,14.,17.);}
 7=>{p.circle_stroke(r.center(),9.,stroke);line(7.,12.,11.,16.);line(11.,16.,17.,9.);}
 8=>{p.circle_stroke(at(10.,10.),7.,stroke);line(15.,15.,22.,22.);}
 9=>{for (y,x) in [(5.,9.),(12.,16.),(19.,6.)]{line(2.,y,x-3.,y);line(x+3.,y,22.,y);p.circle_stroke(at(x,y),2.5,stroke);}}
 _=>{boxx(4.,2.,16.,20.);if id==5||id==0{line(8.,13.,16.,13.);line(12.,9.,12.,17.);}if id==0{line(5.,6.,19.,6.);}if id==11{line(8.,9.,16.,9.);line(8.,14.,16.,14.);}}}
}
/// 풀기 한 건. files가 있으면 여러 압축파일을 차례로 푼다.
#[derive(Clone,Default)]
struct Plan{list:Option<Arc<List>>,files:Vec<PathBuf>,out:PathBuf,sel:Sel,cfg:Settings,pw:String,approved:bool,
 /// 경고를 이미 보여 준 압축파일 (여러 개를 풀 때만 사용)
 known:Vec<PathBuf>,
 /// 여러 압축파일을 각자 위치에 풀 때의 방식. 없으면 out 아래 이름 폴더에 푼다.
 mode:Option<usize>,
 /// 맨 위 폴더의 새 이름과, 다 풀고 보여 줄 결과.
 root:Option<String>,found:Vec<PathBuf>}
impl Plan{
 fn place(&self,l:&List)->flow::Spot{match self.mode{
  Some(m)=>flow::spot(l,&self.sel,&base_of(&l.path,&self.cfg,m),m,&self.cfg),
  None=>{let out=flow::free_folder(&destination(l,&self.out,2));flow::Spot{found:vec![out.clone()],out,root:None}}}}
 fn at(mut self,s:flow::Spot)->Self{self.out=s.out;self.root=s.root;self.found=s.found;self}
}
fn base_of(p:&Path,s:&Settings,mode:usize)->PathBuf{if mode==0||s.dest.is_empty(){parent(p).into()}else{PathBuf::from(&s.dest)}}
/// 작업 중에 푸는 곳을 보여 준다.
fn tell(j:&Job,out:&Path,found:&[PathBuf]){let p=if let [one]=found{one}else{out};j.lock().unwrap().detail=format!("푸는 곳   {}",flow::tail(p,52));}
/// 여러 압축파일 풀기의 진행 상태. 암호가 필요한 것은 뒤로 미루고 나머지를 먼저 푼다.
struct Batch{left:Vec<(PathBuf,Option<(List,String)>)>,bad:Vec<(PathBuf,anyhow::Error)>,done:usize,found:Vec<PathBuf>}
impl Batch{
 fn run(&mut self,p:&Plan,pw:&str,skip:bool,j:&Job)->Result<Done>{
 let s=&p.cfg;let mut ask=None;let mut locked=vec![];let mut ready=vec![];let mut names=vec![];
 // 1. 목록을 모두 읽고 경고 확장자가 있으면 풀기 전에 묻는다.
 for (f,old) in std::mem::take(&mut self.left){checkpoint(j)?;
  let r=match old{Some(v)=>Ok(v),None=>scan(&f,s,pw,j).map(|l|(l,pw.to_owned())).map_err(|e|password::mark(e,&f,pw))};
  match r{Ok((l,q))=>{if !(p.approved&&p.known.contains(&f)){names.extend(flow::risky(&l,&p.sel,s).into_iter().map(|n|format!("{} › {n}",leaf(&f))));}ready.push((f,l,q))}
   Err(e)if flow::cancelled(&e)=>return Err(e),
   Err(e)if e.downcast_ref::<Ask>().is_some()&&!skip=>{ask.get_or_insert(e);locked.push((f,None));}
   Err(e)=>self.bad.push((f,e))}}
 if !names.is_empty(){let mut p=p.clone();p.pw=pw.into();p.known.extend(ready.iter().map(|x|x.0.clone()));
  p.files=ready.into_iter().map(|x|x.0).chain(locked.into_iter().map(|x|x.0)).chain(self.bad.drain(..).map(|x|x.0)).collect();return Ok(Done::Risk(p,names))}
 // 2. 푼다. 파일마다 암호가 다를 수 있어 목록을 연 암호와 방금 받은 암호를 차례로 써 본다.
 for (f,l,q) in ready{let to=p.place(&l);
  tell(j,&flow::home(&to.found,&to.out),&to.found);
  let go=|pw:&str|password::need(&l,&p.sel,pw).and_then(|_|flow::room(&l,&p.sel,&to.out)).and_then(|_|extract_as(&l,&to.out,to.root.as_deref(),&p.sel,s,pw,j)).map_err(|e|password::mark(e,&f,pw));
  let mut r=go(&q);if q!=pw&&r.as_ref().is_err_and(|e|e.downcast_ref::<Ask>().is_some()){r=go(pw)}
  match r{Ok(_)=>{self.done+=1;self.found.extend(to.found)}
   Err(e)if flow::cancelled(&e)=>return Err(e),
   Err(e)if e.downcast_ref::<Ask>().is_some()&&!skip=>{ask.get_or_insert(e);locked.push((f,Some((l,q))));}
   Err(e)=>self.bad.push((f,e))}}
 self.left=locked;if let Some(e)=ask{return Err(e)}
 flow::partial(p.files.len(),self.bad.drain(..).map(|(f,e)|(leaf(&f),e)).collect())?;Ok(Done::Extracted(flow::home(&self.found,&p.out),self.found.clone(),format!("압축파일 {}개",self.done)))
 }
}
impl Screen{
 /// 묻지 않고 바로 푸는 명령이면 풀기 방식을 돌려준다.
 fn direct(&self,a:&str)->Option<usize>{match a{"여기 풀기"=>Some(0),"자동 풀기"=>Some(1),"이름 폴더에 풀기"=>Some(2),"압축 풀기" if self.cfg.auto=>Some(1),_=>None}}
 /// 풀기를 시작한다. 경고 확장자나 암호가 있을 때만 먼저 묻는다.
 fn unpack(&mut self,ctx:&egui::Context,p:Plan){
 if let Some(l)=&p.list{
  let names=flow::risky(l,&p.sel,&p.cfg);
  if !p.approved&&!names.is_empty(){self.warn(p,names);return}
  let l=l.clone();
  self.start_pw(ctx,l.path.clone(),p.pw.clone(),move|j,pw|{
   password::need(&l,&p.sel,pw)?;flow::room(&l,&p.sel,&p.out)?;
   tell(j,&p.out,&p.found);let m=extract_as(&l,&p.out,p.root.as_deref(),&p.sel,&p.cfg,pw,j)?;Ok(Done::Extracted(flow::home(&p.found,&p.out),p.found.clone(),m))});
  return
 }
 let skip=Arc::new(AtomicBool::new(false));let give_up=skip.clone();
 let state=Mutex::new(Batch{left:p.files.iter().map(|f|(f.clone(),None)).collect(),bad:vec![],done:0,found:vec![]});
 self.start_pw(ctx,PathBuf::new(),p.pw.clone(),move|j,pw|state.lock().unwrap().run(&p,pw,give_up.load(Ordering::Relaxed),j));
 if let Some(r)=&mut self.pending{r.skip=Some(skip);}
 }
 fn warn(&mut self,p:Plan,names:Vec<String>){self.risk=names;self.plan=Some(p);self.dlg="실행 파일 주의";}
 fn approve(&mut self,ctx:&egui::Context){self.dlg="";if std::mem::take(&mut self.asking){self.cleared.extend(std::mem::take(&mut self.risk));self.note="확인했습니다. 다시 끌어다 놓으면 풀립니다.".into();return}if let Some(mut p)=self.plan.take(){p.approved=true;self.unpack(ctx,p)}}
 /// start와 같지만, 암호가 필요하거나 틀리면 암호 창을 띄우고 같은 작업을 다시 실행한다.
 fn start_pw(&mut self,ctx:&egui::Context,path:PathBuf,pw:String,work:impl Fn(&Job,&str)->Result<Done>+Send+Sync+'static){
 if self.task.is_some(){return}
 let p=path.clone();let work=Arc::new(move|j:&Job,pw:&str|work(j,pw).map_err(|e|password::mark(e,&p,pw)));
 self.pending=Some(Retry{path,note:String::new(),pw,asked:false,focus:false,skip:None,work});self.run_pending(ctx);
 }
 fn run_pending(&mut self,ctx:&egui::Context){
 if let Some(r)=&self.pending{let(work,pw)=(r.work.clone(),r.pw.clone());self.start(ctx,move|j|work(j,&pw));}
 }
 fn retry(&mut self,ctx:&egui::Context){
 if let Some(r)=&mut self.pending{r.pw=std::mem::take(&mut self.pass);r.asked=true;self.dlg="";self.run_pending(ctx);}
 }
 /// 창의 취소 단추. 여러 개를 풀던 중이면 암호가 걸린 파일만 빼고 결과를 알린다.
 fn dismiss(&mut self,ctx:&egui::Context){
 if self.dlg=="작업 완료"{let quit=self.ended.as_ref().is_some_and(|e|e.quit);if self.settle(){self.save();}if quit&&self.msg.is_empty(){ctx.send_viewport_cmd(ViewportCommand::Close);}return}
 if self.dlg=="암호로 열기"{if let Some(skip)=self.pending.as_ref().and_then(|r|r.skip.clone()){skip.store(true,Ordering::Relaxed);self.dlg="";self.pass.clear();self.run_pending(ctx);return}}
 self.cancel();
 }
 /// 새 압축 창에서 저장 이름을 고른 뒤 압축한다. 실패하면 고른 파일이 남아 있는 창으로 돌아온다.
 fn pack_to(&mut self,ctx:&egui::Context,p:PathBuf){
 let v=self.paths.clone();let mut s=self.pack.clone();if s.level!=7{s.alg=0}
 let pw=if matches!(FORMATS[s.format],"zip"|"7z"){self.pass.clone()}else{String::new()};
 self.dlg="";self.back="새 압축";self.start(ctx,move|j|{let msg=create(&v,&p,&s,&pw,j)?;Ok(Done::Packed(p,pw,msg))});
 }
 fn cancel(&mut self){self.dlg="";self.pass.clear();self.pending=None;self.action.clear();self.plan=None;self.asking=false;self.ended=None;self.oneshot=false;}
 /// 실패나 취소 뒤 정리. 돌아갈 창이 있으면 입력한 내용을 그대로 두고 다시 연다.
 fn step_back(&mut self,back:&'static str){let pass=std::mem::take(&mut self.pass);self.cancel();if !back.is_empty(){self.pass=pass;self.dlg=back;}}
 fn finish(&mut self,ctx:&egui::Context,close:bool)->bool{
 let quit=std::mem::take(&mut self.oneshot)&&close;if quit{ctx.send_viewport_cmd(ViewportCommand::Close);}quit
 }
 /// 자동 닫기를 껐으면 완료 창을 준비한다. finish보다 먼저 불러야 우클릭 작업인지 알 수 있다.
 fn announce(&mut self,pack:bool,title:&str,detail:String,folder:PathBuf){
 if if pack{self.cfg.close_pack}else{self.cfg.close_unpack}{return}
 self.ended=Some(Ended{title:title.into(),detail,folder,pack,quit:self.oneshot,auto:false});self.dlg="작업 완료";
 }
 /// 완료 창을 정리하고, 설정이 바뀌어 저장해야 하는지 돌려준다.
 fn settle(&mut self)->bool{
 self.dlg="";let Some(e)=self.ended.take()else{return false};
 if e.auto{if e.pack{self.cfg.close_pack=true}else{self.cfg.close_unpack=true}}e.auto
 }
 /// 고른 항목 전부를 압축파일 하나로 묶는다.
 fn pack_now(&mut self,ctx:&egui::Context,v:Vec<PathBuf>,k:&str,each:bool){
 let k=k.to_owned();let mut s=self.cfg.clone();s.split=0;if s.level!=7{s.alg=0}
 self.start(ctx,move|j|{
  if each{return Ok(Done::Each(flow::pack_each(&v,&k,&s,j)?))}
  let k=flow::holds(&v,&k);let out=flow::target(&v,&k)?;let m=create(&v,&out,&s,"",j)?;
  Ok(Done::Packed(out,String::new(),m))
 });
 }
 /// 탐색기에서 넘어온 명령을 실행한다.
 fn open_with(&mut self,ctx:&egui::Context,flag:&str,mut v:Vec<PathBuf>){
 self.small_start();
 let format=FORMATS[self.cfg.format];
 if flow::PACK.contains(&flag){
  if flag=="--setup"||flag=="--new"&&!self.cfg.quick_zip{self.show_new(v);return}
  self.oneshot=true;
  self.pack_now(ctx,v,match flag{"--7z"=>"7z","--zip"|"--quick"=>"zip",_=>format},flag=="--each");return
 }
 let mode=match flag{"--here"=>Some(0),"--auto"=>Some(1),"--named"=>Some(2),_=>None};
 self.oneshot=mode.is_some()||flag=="--choose";
 if mode.is_some()&&v.len()>1{self.unpack(ctx,Plan{files:v,mode,cfg:self.cfg.clone(),..Default::default()});return}
 self.action=match flag{"--here"=>"여기 풀기","--auto"=>"자동 풀기","--named"=>"이름 폴더에 풀기","--choose"=>"지정 폴더에 풀기","--test"=>"압축파일 검사",_=>""}.into();
 if let Some(p)=v.pop(){self.load(ctx,p,String::new());}
 }
 fn start(&mut self,ctx:&egui::Context,work:impl FnOnce(&Job)->Result<Done>+Send+'static){
 if self.task.is_some(){return}self.note.clear();let j=job();let c=j.clone();let ctx=ctx.clone();let wake=self.wake.clone();let(tx,rx)=mpsc::channel();
 std::thread::spawn(move||{let r=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||work(&c))).unwrap_or_else(|_|Err(anyhow::anyhow!("작업 처리 오류 · 원본을 확인하세요")));let _=tx.send(r);wake.get().unwrap_or(&ctx).request_repaint();});
 self.task=Some(Task{rx,j,start:Instant::now(),hidden:false});
 }
 fn save(&mut self){if let Err(e)=self.cfg.save(){self.msg=format!("설정 저장 실패 · {e}");}}
 fn reset(&mut self){self.list=None;self.shown.take();self.folder.clear();self.tree.clear();self.sel.clear();self.query.clear();self.key.clear();self.texture=None;self.cleared.clear();self.tug=false;}
 fn load(&mut self,ctx:&egui::Context,p:PathBuf,pw:String){
 if kind(&p)=="001"{self.dlg="";self.join(ctx,p);return}
 let s=self.cfg.clone();self.start_pw(ctx,p.clone(),pw,move|j,pw|Ok(Done::Opened(scan(&p,&s,pw,j)?,pw.into())));
 }
 fn accept(&mut self,l:List,pw:String){
 self.reset();self.pending=None;self.key=pw;
 for it in &l.items{for(i,_)in it.name.match_indices('/'){self.tree.insert(it.name[..i].to_owned());}if it.dir{self.tree.insert(it.name.clone());}}
 if self.cfg.remember{self.cfg.recent.retain(|p|*p!=l.path);self.cfg.recent.insert(0,l.path.clone());self.cfg.recent.truncate(12);self.save();}
 self.list=Some(Arc::new(l));
 }
 fn poll(&mut self,ctx:&egui::Context){
 // 작업창에서 환경설정을 보는 동안 작업은 계속하고, 결과는 설정을 닫은 뒤에 처리한다.
 if self.small.is_some()&&self.dlg=="환경설정"{return}
 let Some(t)=&self.task else{return};let Ok(r)=t.rx.try_recv()else{ctx.request_repaint_after(Duration::from_millis(100));return};self.task=None;self.auto_at=None;
 let retry=self.pending.take();let back=std::mem::take(&mut self.back);
 // 물어서 받은 암호가 맞았으면, 열려 있는 같은 파일에서는 다시 묻지 않는다.
 if let (Ok(_),Some(v),Some(l))=(&r,&retry,&self.list){if v.asked&&v.path==l.path{self.key=v.pw.clone();}}
 match r{
 Ok(Done::Opened(l,pw))=>{self.accept(l,pw);self.dlg=if self.ended.is_some(){"작업 완료"}else{""};let a=std::mem::take(&mut self.action);if !a.is_empty(){self.command(ctx,&a)}}
 Ok(Done::Viewed)=>(),
 Ok(Done::Ready)=>self.note="암호를 확인했습니다. 다시 끌어다 놓으면 풀립니다.".into(),
 Ok(Done::Message(x))=>self.msg=x,
 // 성공은 팝업 없이 아래 상태 줄에만 남긴다. 우클릭 작업은 설정에 따라 바로 닫는다.
 Ok(Done::Packed(p,pw,x))=>{self.last=Some(parent(&p).into());if self.after{open_folder(parent(&p))}self.announce(true,"압축을 마쳤습니다.",leaf(&p),parent(&p).into());if !self.finish(ctx,self.cfg.close_pack)&&self.small.is_none(){let note=format!("압축 완료 · {} · {}",leaf(&p),x.lines().next().unwrap_or_default());self.load(ctx,p,pw);self.note=note;}}
 Ok(Done::Each(p))=>{self.last=Some(parent(&p).into());if self.after{open_folder(parent(&p))}self.announce(true,"각각 압축을 마쳤습니다.",leaf(parent(&p)),parent(&p).into());self.finish(ctx,self.cfg.close_pack);self.note="각각 압축 완료".into();}
 Ok(Done::Extracted(p,found,x))=>{self.last=Some(p.clone());if self.after{open_found(&p,&found)}else if !cfg!(test){reveal::later(found.clone())}self.announce(false,"압축 풀기를 마쳤습니다.",x.lines().next().unwrap_or_default().into(),p.clone());self.finish(ctx,self.cfg.close_unpack);self.note=format!("풀기 완료 · {} · {}",x.lines().next().unwrap_or_default().replace(" · 0개 제외","").replace(" · 이전 파일 보존 0개",""),flow::tail(&p,34));self.found=Some((self.note.clone(),p,found));}
 Ok(Done::Risk(p,names))=>self.warn(p,names),
 Ok(Done::Image(name,img))=>self.texture=Some((name,ctx.load_texture("사진",img,TextureOptions::LINEAR))),
 Err(e)if flow::cancelled(&e)=>{let quit=self.oneshot;self.step_back(back);if quit{ctx.send_viewport_cmd(ViewportCommand::Close);}self.note="작업을 취소했습니다.".into();}
 Err(e)=>match (e.downcast_ref::<Ask>(),retry){
  // 암호 문제면 암호를 받은 뒤 하던 작업을 이어서 한다. oneshot은 그대로 둔다.
  (Some(ask),Some(mut v))=>{v.note=format!("{}\n{}",leaf(&ask.path),ask.note());v.focus=true;self.pending=Some(v);self.dlg="암호로 열기";self.pass.clear();}
  _=>{self.step_back(back);self.msg=flow::explain(&e);}
 }
 }}
 fn view(&self)->Arc<Vec<Item>>{
 let Some(l)=&self.list else{return Default::default()};let mut shown=self.shown.borrow_mut();
 if let Some((k,rows))=&*shown{if Arc::ptr_eq(&k.0,l)&&k.1==self.folder&&k.2==self.query&&(k.3,k.4,k.5,k.6)==(self.filter,self.cfg.flat,self.sort,self.reverse){return rows.clone()}}
 let rows=Arc::new(self.rows());*shown=Some(((l.clone(),self.folder.clone(),self.query.clone(),self.filter,self.cfg.flat,self.sort,self.reverse),rows.clone()));rows
 }
 fn rows(&self)->Vec<Item>{
 let Some(l)=&self.list else{return vec![]};let mut rows=vec![];let q=self.query.to_lowercase();
 if q.is_empty()&&!self.cfg.flat{for name in &self.tree{if above(name)==self.folder{rows.push(Item{name:name.clone(),dir:true,..Default::default()});}}}
 for it in &l.items{if q.is_empty(){if !self.cfg.flat&&(it.dir||above(&it.name)!=self.folder){continue}if self.cfg.flat&&!self.folder.is_empty()&&!it.name.starts_with(&format!("{}/",self.folder)){continue}}
 else if !match self.filter{1=>matches_ext(&it.name,&q),2=>it.size>=q.parse::<u64>().unwrap_or(u64::MAX).saturating_mul(1024),3=>it.date.contains(&q),_=>it.name.to_lowercase().contains(&q)}{continue}
 rows.push(it.clone())}
 rows.sort_by(|a,b|b.dir.cmp(&a.dir).then_with(||{let ord=match self.sort{1=>a.size.cmp(&b.size),2=>a.packed.cmp(&b.packed),5=>a.date.cmp(&b.date),_=>a.name.cmp(&b.name)};if self.reverse{ord.reverse()}else{ord}}));rows
 }
 fn enabled(&self,a:&str)->bool{
 if self.task.is_some()||!self.dlg.is_empty()||!self.msg.is_empty(){return false}
 let edit=self.list.as_ref().is_some_and(|l|kind(&l.path)=="zip"&&!l.items.iter().any(|i|i.attr=="암호화"));
 match a{
 "파일 추가"|"압축파일 설명 편집"=>edit,"파일 삭제"=>edit&&!self.sel.is_empty(),"이름 바꾸기"=>edit&&self.sel.len()==1,
 "선택 풀기"|"파일 경로 복사"=>!self.sel.is_empty(),"최근 파일"=>!self.cfg.recent.is_empty(),
 "압축파일 닫기"|"다른 이름으로 저장"|"저장 폴더 열기"|"압축 풀기"|"자동 풀기"|"이름 폴더에 풀기"|"여기 풀기"|"지정 폴더에 풀기"|"찾기"|"다음 찾기"|"전체 선택"|"선택 반전"|"확장자별 검색"|"크기별 검색"|"날짜별 검색"|"압축 형식 변환"|"폴더 트리"|"압축파일 설명"|"이미지 미리보기"|"하위 파일 함께 보기"=>self.list.is_some(),_=>true}
 }
 fn join(&mut self,ctx:&egui::Context,p:PathBuf){
 if self.task.is_some(){return}
 if let Some(out)=FileDialog::new().set_file_name(stem(&p)).save_file(){let out=save_as(out,&kind(Path::new(&stem(&p))));self.start(ctx,move|j|Ok(Done::Message(join_file(&p,&out,j)?)))}
 }
 fn show_batch(&mut self,v:Vec<PathBuf>){
 // 정해 둔 위치가 없으면 첫 파일이 있는 폴더를 채워 바로 풀 수 있게 한다.
 self.path=v.first().map(|p|base_of(p,&self.cfg,1).display().to_string()).unwrap_or_default();
 self.multi=v;self.collision=self.cfg.collision;self.after=self.cfg.open;self.pass.clear();self.dlg="일괄 풀기";
 }
 fn show_new(&mut self,v:Vec<PathBuf>){self.paths=v;self.pack=self.cfg.clone();self.pass.clear();self.path.clear();self.individual=false;self.after=false;self.dlg="새 압축";}
 fn command(&mut self,ctx:&egui::Context,a:&str){
 if !self.enabled(a){return}let l=self.list.clone();let cfg=self.cfg.clone();let pw=self.key.clone();
 match a{
 "열기"=>if let Some(p)=dialog().pick_file(){self.load(ctx,p,String::new())},
 "새 압축"=>self.show_new(vec![]),
 "최근 파일"=>self.dlg="최근 파일",
 "압축파일 닫기"=>self.reset(),
 "새 창"=>{if let Ok(p)=std::env::current_exe(){let _=Command::new(p).spawn();}},
 "종료"=>ctx.send_viewport_cmd(ViewportCommand::Close),
 "저장 폴더 열기"=>open_folder(parent(&l.unwrap().path)),
 "설치 폴더 열기"=>if let Ok(p)=std::env::current_exe(){open_folder(parent(&p))},
 "다른 이름으로 저장"=>{let l=l.unwrap();if let Some(p)=FileDialog::new().set_file_name(leaf(&l.path)).save_file(){let p=save_as(p,&kind(&l.path));self.start(ctx,move|j|{stage(j,"사본 저장",0,1);let mut t=tempfile::NamedTempFile::new_in(parent(&p))?;std::io::copy(&mut fs::File::open(&l.path)?,&mut t)?;t.persist_noclobber(&p)?;Ok(Done::Message(format!("저장 완료\n{}",p.display())))})}},
 "압축 풀기"|"자동 풀기"|"여기 풀기"|"이름 폴더에 풀기" if self.direct(a).is_some()=>{let l=l.unwrap();let mode=self.direct(a).unwrap();
  self.after=cfg.open;let to=flow::spot(&l,&Sel::new(),&base_of(&l.path,&cfg,mode),mode,&cfg);self.unpack(ctx,Plan{list:Some(l),cfg,pw,..Default::default()}.at(to));}
 "압축 풀기"|"지정 폴더에 풀기"|"선택 풀기"=>{let l=l.unwrap();self.path=base_of(&l.path,&cfg,1).display().to_string();self.after=cfg.open;self.pass=pw;self.mode=cfg.auto as usize;self.collision=cfg.collision;self.dlg=if a=="선택 풀기"{"선택 풀기"}else{"압축 풀기"};},
 "압축파일 검사"=>if let Some(l)=l{
    self.start_pw(ctx,l.path.clone(),pw,move|j,pw|{
       if let Err(e)=verify(&l,&cfg,pw,j){
          let e=password::mark(e,&l.path,pw);if e.downcast_ref::<Ask>().is_some(){return Err(e)}
          if e.to_string().eq_ignore_ascii_case("Invalid checksum"){
             return Ok(Done::Message(format!("압축파일 검사 실패 · {}\n저장된 검사값과 실제 내용이 다릅니다. 파일이 손상됐을 수 있습니다.",leaf(&l.path))))
          }
          return Err(e)
       }
       Ok(Done::Message(format!("압축파일 검사 통과 · {}개 항목\n악성코드 검사와는 별개입니다.",l.items.len())))
    })
 }else if let Some(p)=dialog().pick_file(){
    if kind(&p)=="001"{self.msg="먼저 분할 파일을 합친 후 검사하세요.".into();return}
    self.action=a.into();
    self.load(ctx,p,String::new());
 },
 "파일 해시값 확인"=>if let Some(p)=FileDialog::new().pick_file(){self.start(ctx,move|j|Ok(Done::Message(format!("SHA-256\n{}\n{}",leaf(&p),digest(&p,j)?))))},
 "압축 성능 테스트"=>if let Some(p)=FileDialog::new().pick_file(){self.start(ctx,move|j|{let tmp=tempfile::tempdir()?;let mut results=String::new();for k in ["zip","7z"]{let dst=tmp.path().join(format!("bench.{k}"));let t=Instant::now();let mut s=cfg.clone();s.split=0;s.verify=false;create(&[p.clone()],&dst,&s,"",j)?;let elapsed=t.elapsed();let lst=scan(&dst,&s,"",j)?;verify(&lst,&s,"",j)?;results+=&format!("{k}  {}  {:.3}초 · 검사 통과\n",human(lst.packed),elapsed.as_secs_f32());}Ok(Done::Message(results))})},
 "분할 파일 합치기"=>if let Some(p)=FileDialog::new().add_filter("첫 조각",&["001"]).pick_file(){self.join(ctx,p)},
 "분할 압축"=>{self.show_new(vec![]);self.pack.split=100;},
 "일괄 풀기"=>if let Some(v)=dialog().pick_files(){self.show_batch(v)},
 "압축 형식 변환"=>{self.pack=cfg;self.pass=self.key.clone();self.dlg="압축 형식 변환";},
 "이름 바꾸기"|"압축파일 설명 편집"|"파일 삭제"|"파일 추가"=>{self.paths.clear();self.path=if a=="이름 바꾸기"{self.sel.first().unwrap().clone()}else{l.unwrap().comment.clone()};self.dlg=match a{"이름 바꾸기"=>"이름 바꾸기","압축파일 설명 편집"=>"압축파일 설명 편집","파일 추가"=>"파일 추가",_=>"파일 삭제"};}
 "파일 경로 복사"=>ctx.copy_text(self.sel.iter().cloned().collect::<Vec<_>>().join("\r\n")),
 "전체 선택"|"선택 반전"=>self.sel=self.rows().into_iter().map(|x|x.name).filter(|x|a=="전체 선택"||!self.sel.contains(x)).collect(),
 "찾기"|"확장자별 검색"|"날짜별 검색"|"크기별 검색"=>{self.focus=true;self.query.clear();self.filter=match a{"확장자별 검색"=>1,"크기별 검색"=>2,"날짜별 검색"=>3,_=>0};}
 "다음 찾기"=>{let v=self.rows();if !v.is_empty(){let i=v.iter().position(|x|self.sel.contains(&x.name)).map_or(0,|i|(i+1)%v.len());self.sel=Sel::from([v[i].name.clone()]);self.jump=Some(i);}},
 "프로그램 정보"=>self.msg=format!("ONGI ZIP  {}   ·   온기집\nWindows x64  /  개인·기업·학교·공공기관 무료\n광고·계정·자동 업로드 없음",env!("CARGO_PKG_VERSION")),
 "단축키 안내"=>self.msg=KEYS.iter().map(|(t,_,_,_,k)|format!("{k}     {t}")).collect::<Vec<_>>().join("\n"),
 "사용 설명서"=>self.msg=include_str!("../사용 설명서.md").into(),
 "오픈소스 라이선스"=>self.msg=include_str!("../라이선스.md").into(),
 "폴더 트리"|"압축파일 설명"|"이미지 미리보기"|"상태 표시줄"|"도구 모음"|"하위 파일 함께 보기"|"항상 위에 표시"=>{
 let c=&mut self.cfg;match a{"폴더 트리"=>c.tree=!c.tree,"압축파일 설명"=>c.comment=!c.comment,"이미지 미리보기"=>c.right=!c.right,"상태 표시줄"=>c.status=!c.status,"도구 모음"=>c.toolbar=!c.toolbar,"하위 파일 함께 보기"=>c.flat=!c.flat,_=>c.top=!c.top}
 // 남아 있던 결과 문구 때문에 상태 줄이 안 꺼지거나, 좁은 창에서 정보창이 말없이 숨는 일을 막는다.
 self.note.clear();if a=="이미지 미리보기"&&self.cfg.right&&ctx.screen_rect().width()<=945.{self.note="창을 더 넓히면 오른쪽에 미리보기가 나타납니다.".into();}self.save();}
 _=>{self.page=PREF.iter().position(|t|*t==a).unwrap_or(0);self.edit=cfg;self.dlg="환경설정";}
 }}

 /// 누른 채 옮기는 메뉴 조작을 돕는다. egui는 버튼을 누른 동안 다른 항목을 강조하거나 펼치지 않으므로,
 /// 메뉴에서 누르면 바로 펼치고, 옮기는 동안은 마우스를 올린 것으로, 놓으면 그 자리를 고른 것으로 바꿔 전달한다.
 pub fn menu_input(&mut self,raw:&mut RawInput){
 let mut out=Vec::with_capacity(raw.events.len()+2);
 // 끌어 놓을 때는 버튼을 놓은 신호를 Windows가 가져가므로 대신 알려 준다.
 if let Some(pos)=self.let_go.take(){self.holding=false;out.push(Event::PointerButton{pos,button:PointerButton::Primary,pressed:false,modifiers:raw.modifiers});out.push(Event::PointerGone);}
 for e in std::mem::take(&mut raw.events){
  let Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers}=e else{out.push(e);continue};
  let title=self.bars.iter().any(|r|r.contains(pos));let item=self.drop.is_some_and(|r|r.contains(pos));
  let mut tap=||for pressed in [true,false]{out.push(Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers});};
  if pressed{self.holding=title||item;if title{tap()}else if !item{out.push(e)}}
  else if !std::mem::take(&mut self.holding){out.push(e)}
  else if item{tap()}else if !title{self.shut=true;}
 }
 raw.events=out;
 }
 fn colors(&self,ctx:&egui::Context)->look::Palette{
    let id=if self.dlg=="환경설정"{self.edit.theme}else{self.cfg.theme};
    look::palette(id,ctx)
 }
 fn menu(&mut self,ui:&mut Ui,index:usize,cmd:&mut Option<String>){
    let (name,entries)=MENUS[index];
    let live=ui.is_enabled();
    let button=ui.menu_button(RichText::new(name).size(14.),|ui|{
       if self.shut{ui.close_menu();}
       // 현재 글꼴로 두 열을 따로 측정해 메뉴마다 같은 여백만 남긴다.
       let font=TextStyle::Button.resolve(ui.style());
       let measure=|s:&str|ui.painter().layout_no_wrap(s.into(),font.clone(),Color32::WHITE).size().x.ceil();
       let shortcut=|a:&str|KEYS.iter().find(|v|v.0==a).map(|v|v.4).unwrap_or("");
       let mark=if name=="보기"{"     "}else{""};
       let mut labels=0_f32;
       let mut keys=0_f32;
       for a in entries.split('|').filter(|a|*a!="-"){
          labels=labels.max(measure(a));
          keys=keys.max(measure(shortcut(a)));
       }
       let gap=if keys>0.{16.}else{0.};
       ui.set_width(measure(mark)+labels+gap+keys);
       for a in entries.split('|'){
         if a=="-"{ui.separator();continue;}
         let key=shortcut(a);
         let enabled=self.enabled(a);let check=match a{
            "폴더 트리"=>self.cfg.tree,"상태 표시줄"=>self.cfg.status,
            "도구 모음"=>self.cfg.toolbar,"이미지 미리보기"=>self.cfg.right,
            "압축파일 설명"=>self.cfg.comment,"항상 위에 표시"=>self.cfg.top,
            "하위 파일 함께 보기"=>self.cfg.flat,_=>false
         };
         let row=ui.add_enabled(enabled,Button::new(format!("{mark}{a}")).shortcut_text(key));
         if check{
            let o=row.rect.left_center();
            let stroke=Stroke::new(1.5_f32,ui.visuals().text_color());
            ui.painter().line_segment([o+vec2(1.,0.),o+vec2(4.,3.)],stroke);
            ui.painter().line_segment([o+vec2(4.,3.),o+vec2(10.,-4.)],stroke);
         }
         if row.clicked(){
            *cmd=Some(a.into());ui.close_menu();
         }
       }
       self.drop=Some(ui.min_rect().expand(6.));
    });
    if live{self.bars.push(button.response.rect);}
 }
 fn main_ui(&mut self,ctx:&egui::Context){
 let colors=self.colors(ctx);
 let look::Palette{ink,accent,surface:back,panel,dim,line,..}=colors;
 let pad=|c|Frame::new().fill(c).inner_margin(Margin::symmetric(12,8));
 self.bars.clear();self.drop=None;
 let mut cmd=None::<String>;let l=self.list.clone();let modal=!self.dlg.is_empty()||!self.msg.is_empty()||self.task.as_ref().is_some_and(|t|!t.hidden);
 TopBottomPanel::top("top").frame(Frame::new().fill(colors.bar)).show(ctx,|ui|{
 if modal{ui.disable();}
 let narrow=ui.available_width()<865.;
 Frame::new().inner_margin(Margin::symmetric(if narrow{9}else{16},6)).show(ui,|ui|{
    egui::menu::bar(ui,|ui|{
       ui.spacing_mut().item_spacing.x=if narrow{4.}else{5.};
       ui.spacing_mut().button_padding=vec2(if narrow{6.}else{9.},6.);
       ui.set_min_height(33.);
       look::brand(ui);
       ui.label(RichText::new("ONGI").font(look::bold(17.)));
       ui.label(RichText::new("ZIP").size(13.));
       ui.add_space(if narrow{4.}else{11.});
       if self.cfg.toolbar&&self.cfg.toolbar_items[0] {
         if look::primary(ui,colors,"새 압축",if narrow{74.}else{91.},32.).on_hover_text("Ctrl+N").clicked(){cmd=Some("새 압축".into());}
         ui.add_space(4.);
       }
       for i in 0..5{self.menu(ui,i,&mut cmd);}
       ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
         self.menu(ui,5,&mut cmd);
         if ui.button(RichText::new("환경설정").size(14.)).on_hover_text("F5").clicked(){cmd=Some("환경설정".into());}
       });
    });
 });
 let rule=|ui:&mut Ui|{
    let y=ui.cursor().top()-3.;
    ui.painter().hline(ui.max_rect().x_range(),y,Stroke::new(1.0_f32,line));
 };
 if self.cfg.toolbar && self.cfg.toolbar_items[1..9].iter().any(|&v|v){
    rule(ui);
    Frame::new().fill(colors.bar).inner_margin(Margin::symmetric(12,1)).show(ui,|ui|{
      let compact=ui.available_width()<855.;
      ui.horizontal(|ui|{
         ui.set_height(36.);
         ui.spacing_mut().item_spacing.x=3.;
         // 시작 화면에는 압축파일을 열지 않아도 쓸 수 있는 도구만 표시한다.
         if l.is_none(){
            for (id,a) in [(1,"열기"),(2,"일괄 풀기"),(12,"분할 압축"),(13,"분할 파일 합치기"),(7,"압축파일 검사")]{
               if matches!(id,1|7)&&!self.cfg.toolbar_items[id]{continue}
               if matches!(id,12|7){ui.add(Separator::default().vertical().spacing(11.).shrink(7.));}
               let title=match id{1=>"압축파일 열기",13 if narrow=>"분할 합치기",_=>a};
               if look::tool(ui,colors,id,title,self.enabled(a),false).on_hover_text(a).clicked(){cmd=Some(a.into());}
            }
            if self.enabled("최근 파일")&&ui.available_width()>105.{
               ui.with_layout(Layout::right_to_left(Align::Center),|ui|{if ui.button("최근 파일").clicked(){cmd=Some("최근 파일".into());}});
            }
            return;
         }
         let mut previous=None;
         for idx in 1..9{
           if !self.cfg.toolbar_items[idx]{continue;}
           let group=match idx{1=>0,2..=4=>1,5|6=>2,_=>3};
           if previous.is_some_and(|prev|prev!=group){ui.add(Separator::default().vertical().spacing(11.).shrink(7.));}
           previous=Some(group);
           let a=TOOLS[idx];
           let on=self.enabled(a);
           let title=if idx==1{"압축파일 열기"}else{a};
           let key=KEYS.iter().find(|v|v.0==a).map(|v|v.4).unwrap_or("");
           let button=look::tool(ui,colors,idx,title,on,compact&&idx>1).on_hover_text(format!("{title}  {key}"));
           if on&&button.clicked(){cmd=Some(a.to_string());}
         }
         if ui.available_width()>198.{
           ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
              ui.spacing_mut().item_spacing.x=6.;
              for a in ["일괄 풀기","분할 압축"]{
                 if ui.add(Button::new(RichText::new(a).size(13.)).fill(panel).corner_radius(6)).clicked(){cmd=Some(a.into());}
              }
           });
         }
      });
    });
 }
 if let Some(archive)=l.as_ref(){
 rule(ui);
 Frame::new().fill(panel).inner_margin(Margin::symmetric(12,2)).show(ui,|ui|{
 ui.horizontal(|ui|{
 if ui.add_enabled(!self.folder.is_empty(),Button::new("↑")).on_hover_text("상위 폴더").clicked(){self.folder=above(&self.folder).into();self.sel.clear();self.query.clear();}
 let width=(ui.available_width()-305.).max(110.);
 ui.allocate_ui_with_layout(vec2(width,29.),Layout::left_to_right(Align::Center),|ui|{
   let name=leaf(&archive.path);
   let w=if self.folder.is_empty(){width}else{width*0.48};
   let link=ui.allocate_ui_with_layout(vec2(w.min(ui.painter().layout_no_wrap(name.clone(),FontId::proportional(self.cfg.font),accent).size().x+4.),26.),Layout::left_to_right(Align::Center),|ui|ui.add(Label::new(RichText::new(&name).color(accent)).truncate().sense(Sense::click()))).inner;
   if link.on_hover_text(&name).clicked(){self.folder.clear();self.sel.clear();self.query.clear();}
   if !self.folder.is_empty(){ui.add(Label::new(format!("›  {}",self.folder)).truncate()).on_hover_text(&self.folder);}
 });
 ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
 let r=ui.add(TextEdit::singleline(&mut self.query).desired_width(208.).hint_text(["이름 검색    Ctrl+F","확장자 (예: csv)","최소 크기 KB","수정 날짜 (YYYY-MM)"][self.filter]).margin(Margin::symmetric(7,5)));
 if r.changed(){self.sel.clear();}if self.focus{r.request_focus();self.focus=false;}
 if !self.query.is_empty()&&ui.button("지우기").clicked(){self.query.clear();self.filter=0;self.sel.clear();}
 });});});
 }
 });
 if self.cfg.status||self.task.is_some()||!self.note.is_empty(){TopBottomPanel::bottom("status").frame(pad(colors.bar)).show(ctx,|ui|{if modal{ui.disable();}ui.horizontal_wrapped(|ui|{
 if let Some(l)=&l{let n=l.items.iter().filter(|x|!x.dir).count();ui.label(format!("파일 {n}개   ·   선택 {}개     원본 {}     압축 {}     절감 {}",self.sel.len(),human(l.total),human(l.packed),ratio(l.total,l.packed)));}
 else{ui.colored_label(dim,"열린 압축파일 없음");}
 ui.with_layout(Layout::right_to_left(Align::Center),|ui|{if let Some(t)=&mut self.task{let title=t.j.lock().unwrap().title.clone();if ui.button(format!("{title}   작업 보기")).clicked(){t.hidden=false}}else if !self.note.is_empty(){
 // 방금 푼 결과는 여기서 바로 열 수 있다. 다른 안내로 바뀌면 단추도 사라진다.
 if let Some((_,home,found))=self.found.as_ref().filter(|f|f.0==self.note){if ui.button("푼 폴더 열기").clicked(){open_found(home,found);}}
 ui.label(&self.note);}else if l.is_some(){ui.colored_label(dim,"준비");}else{ui.colored_label(dim,RichText::new("Ctrl+O  열기       Ctrl+N  새 압축       F5  환경설정").size(13.));}});});});}
 if let Some(l)=&l{
 if self.cfg.comment{TopBottomPanel::bottom("comment").frame(pad(panel)).show(ctx,|ui|{if modal{ui.disable();}ui.label(format!("설명   {}",l.comment));});}
 if self.cfg.tree{SidePanel::left("folders").resizable(true).default_width(195.).width_range(135. ..=320.).frame(pad(panel)).show(ctx,|ui|{if modal{ui.disable();}
 ui.label(RichText::new("폴더").font(look::bold(14.)));ui.separator();ScrollArea::both().show(ui,|ui|{
 if ui.selectable_label(self.folder.is_empty(),leaf(&l.path)).clicked(){self.folder.clear();self.query.clear();self.sel.clear();}
 // 폴더가 많아도 화면에 보이는 줄만 그립니다.
 let h=(ui.text_style_height(&TextStyle::Button)+2.*ui.spacing().button_padding.y).max(ui.spacing().interact_size.y).max(24.);
 for name in &self.tree{let y=ui.cursor().top();if y+h<ui.clip_rect().top()||y>ui.clip_rect().bottom(){ui.allocate_space(vec2(1.,h));continue}
 ui.horizontal(|ui|{ui.add_space((name.matches('/').count() as f32*13.).min(110.));icon(ui,10,accent);
 let r=ui.selectable_label(self.folder==*name,short(name));if r.clicked(){self.folder=name.clone();self.query.clear();self.sel=Sel::from([name.clone()]);}});}
 });});}
 if self.cfg.right&&ctx.screen_rect().width()>945.{SidePanel::right("info").resizable(true).default_width(224.).frame(pad(panel)).show(ctx,|ui|{if modal{ui.disable();}
 ui.label(RichText::new("파일 정보").font(look::bold(14.)));ui.separator();
 let selected=self.sel.first().cloned();if let Some(name)=selected.as_ref(){ui.label(RichText::new(short(name)).strong());
 if self.tree.contains(name){let group:Vec<_>=l.items.iter().filter(|x|!x.dir&&wanted(x,&Sel::from([name.clone()]))).collect();ui.label(format!("폴더 · 파일 {}개\n원본 {}",group.len(),human(group.iter().map(|x|x.size).sum())));}else if let Some(it)=l.items.iter().find(|x|x.name==*name){ui.label(format!("원본  {}\n압축  {}\n방식  {}\nCRC  {}\n{}",human(it.size),it.packed.map(human).unwrap_or("—".into()),it.method,it.crc,it.date));
 if image_file(name)&&!it.dir{if let Some((_,tex))=self.texture.as_ref().filter(|(n,_)|n==name){ui.add(egui::Image::new(tex).max_width(ui.available_width()).max_height(260.).maintain_aspect_ratio(true));}
 else if ui.add_enabled(self.task.is_none()&&it.size<32<<20,Button::new("이미지 미리보기")).clicked(){let l=l.clone();let name=name.clone();let s=self.cfg.clone();let pw=self.key.clone();
 self.start_pw(ctx,l.path.clone(),pw,move|j,pw|{ensure!(l.total<=s.limit<<30,"용량 한도 초과");let mut v=Vec::new();visit(&l,&s,pw,&Sel::from([name.clone()]),j,|_,r|{r.take(32<<20).read_to_end(&mut v)?;Ok(())})?;
 let mut reader=image::ImageReader::new(std::io::Cursor::new(v)).with_guessed_format()?;let mut lim=image::Limits::default();lim.max_image_width=Some(12000);lim.max_image_height=Some(12000);lim.max_alloc=Some(160<<20);reader.limits(lim);let im=reader.decode()?.thumbnail(540,540).to_rgba8();
 Ok(Done::Image(name.clone(),ColorImage::from_rgba_unmultiplied([im.width()as usize,im.height()as usize],im.as_raw())))})}}
 }else{ui.label("폴더");}ui.separator();ui.label(name);}
 else{ui.colored_label(dim,"목록에서 파일을 선택하세요.");}
 ui.add_space(18.);ui.separator();ui.label(RichText::new("자동 풀기 위치").font(look::bold(13.)));ui.label(self.auto_place(l));
 });}
 }
 CentralPanel::default().frame(if l.is_none(){Frame::new().fill(colors.canvas)}else{pad(back)}).show(ctx,|ui|{if modal{ui.disable();}
 if l.is_none(){look::welcome(ui,colors,&mut cmd);return}
 let rows=self.view();let mut widths=[190.,90.,90.,74.,70.,156.,215.,90.,80.,100.,170.];for width in &mut widths{*width*=(self.cfg.font/16.).max(1.);}
 ScrollArea::both().auto_shrink([false,false]).show(ui,|ui|{
 let width:f32=widths.iter().enumerate().filter(|(i,_)|self.cfg.cols[*i]).map(|(_,v)|v).sum();
 ui.set_min_width(width);let h=self.cfg.font+18.;
 let (head,_)=ui.allocate_exact_size(vec2(ui.available_width(),h),Sense::hover());ui.painter().rect_filled(head,0.,panel);
 let mut x=head.left();
 for (i,n)in COLS.iter().enumerate(){if !self.cfg.cols[i]{continue}let rect=Rect::from_min_size(pos2(x,head.top()),vec2(widths[i],h));let a=ui.interact(rect,ui.id().with(("col",i)),Sense::click());
 if a.clicked()&&matches!(i,0|1|2|5){self.reverse=i==self.sort&&!self.reverse;self.sort=i;}
 ui.painter().text(rect.left_center()+vec2(7.,0.),Align2::LEFT_CENTER,*n,FontId::proportional(self.cfg.font),ink);
 ui.painter().vline(rect.right(),rect.y_range(),Stroke::new(1.0_f32,line));x+=widths[i];}
 if rows.is_empty(){ui.label("표시할 항목이 없습니다.");}
 let start=ui.cursor().top();let clip=ui.clip_rect();let n=rows.len();let pitch=h+1.;
 let first=((clip.top()-start)/pitch).max(0.)as usize;let end=(((clip.bottom()-start)/pitch).max(0.)as usize+2).min(n);
 let mut nav=None;let mut view=None;let top=ui.cursor().min;let w=ui.available_width();ui.allocate_space(vec2(w,n as f32*pitch));
 if let Some(i)=self.jump.take(){ui.scroll_to_rect(Rect::from_min_size(pos2(clip.left(),top.y+i as f32*pitch),vec2(clip.width(),h)),Some(Align::Center));}
 for idx in first..end{let it=&rows[idx];let r=Rect::from_min_size(top+vec2(0.,idx as f32*pitch),vec2(w,h));let res=ui.interact(r,ui.id().with(("row",idx)),Sense::click_and_drag());
 // 누른 채 옮기면 끌어서 풀기를 시작한다. 고르지 않은 항목을 끌면 그것만 고른다.
 if res.drag_started_by(PointerButton::Primary){if !self.sel.contains(&it.name){self.pick(&rows,idx,false,false);}self.tug=true;ctx.request_repaint();}
 // 고르지 않은 파일을 우클릭하면 그 파일만 고르고, 이미 고른 파일이면 선택을 유지한다.
 if res.secondary_clicked(){if !self.sel.contains(&it.name){self.pick(&rows,idx,false,false);}}
 // 서로 다른 항목을 빠르게 누르거나 여러 개를 고르는 중인 것은 두 번 클릭으로 보지 않는다.
 let twice=res.double_clicked()&&self.mark.as_deref()==Some(it.name.as_str())&&!ctx.input(|i|i.modifiers.command||i.modifiers.shift);
 if res.clicked(){let m=ctx.input(|i|i.modifiers);self.pick(&rows,idx,m.command,m.shift);}
 if twice{if it.dir{nav=Some(it.name.clone());}else{view=Some(it.name.clone());}}
 res.context_menu(|ui|{for a in ["선택 풀기","이름 바꾸기","파일 경로 복사","파일 삭제"]{if ui.add_enabled(self.enabled(a),Button::new(a)).clicked(){cmd=Some(a.into());ui.close_menu();}}});
 if self.sel.contains(&it.name)||res.hovered(){ui.painter().rect_filled(r,2.,if self.sel.contains(&it.name){ui.visuals().selection.bg_fill}else{panel});}
 let mut x=r.left();for i in 0..11{if !self.cfg.cols[i]{continue}let rect=Rect::from_min_size(pos2(x,r.top()),vec2(widths[i],h));let txt=match i{0=>short(&it.name).into(),1 if !it.dir=>human(it.size),2=>it.packed.map(human).unwrap_or_default(),3=>it.packed.map(|v|ratio(it.size,v)).unwrap_or_default(),4=>if it.dir{"폴더".into()}else{kind(Path::new(&it.name)).to_uppercase()},5=>it.date.clone(),6=>above(&it.name).into(),7=>it.method.clone(),8=>it.attr.clone(),9=>it.crc.clone(),10=>it.note.clone(),_=>String::new()};
 if i==0{let mut u=ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(rect.left_center()+vec2(4.,-12.),vec2(24.,24.))));icon(&mut u,if it.dir{10}else{11},accent);}
 ui.painter().with_clip_rect(rect.intersect(clip)).text(rect.left_center()+vec2(if i==0{33.}else{7.},0.),Align2::LEFT_CENTER,txt,FontId::proportional(self.cfg.font),ink);x+=widths[i];}
 res.on_hover_text(&it.name);
 }
 if let Some(n)=nav{self.folder=n;self.sel.clear();self.query.clear();}
 if let Some(n)=view{self.view_item(ctx,n);}
 });});
 self.shut=false;
 if let Some(c)=cmd{if self.dlg.is_empty()&&self.msg.is_empty(){self.command(ctx,&c)}}
 }
 /// 목록에서 누른 항목을 고른다. Shift는 앞서 누른 항목부터 여기까지, Ctrl은 하나씩 더하고 뺀다.
 fn pick(&mut self,rows:&[Item],i:usize,ctrl:bool,shift:bool){
 let name=&rows[i].name;let from=self.mark.as_ref().filter(|_|shift).and_then(|m|rows.iter().position(|r|r.name==*m));
 if !ctrl{self.sel.clear();}
 if let Some(a)=from{self.sel.extend(rows[a.min(i)..=a.max(i)].iter().map(|r|r.name.clone()));return}
 if !self.sel.insert(name.clone())&&ctrl{self.sel.remove(name);}self.mark=Some(name.clone());
 }
 // 압축파일 안의 문서·사진을 임시 폴더에 풀어 기본 프로그램으로 연다.
 fn view_item(&mut self,ctx:&egui::Context,name:String){
 if self.task.is_some()||!self.dlg.is_empty()||!self.msg.is_empty(){return}let Some(l)=self.list.clone()else{return};
 if let Some(why)=open_item::refuse(&name,&self.cfg){self.msg=why;return}
 let Some(shelf)=self.open_shelf()else{return};
 let s=self.cfg.clone();let pw=self.key.clone();
 self.start_pw(ctx,l.path.clone(),pw,move|j,pw|{password::need(&l,&[name.clone()].into(),pw)?;shelf.open(&l,&name,&s,pw,j,open_item::launch)?;Ok(Done::Viewed)});
 }
 fn open_shelf(&mut self)->Option<Arc<open_item::Shelf>>{
 if self.shelf.is_none(){match open_item::Shelf::create(&open_item::home()){Ok(v)=>self.shelf=Some(Arc::new(v)),Err(e)=>self.msg=format!("파일을 열 수 없습니다.\n{e:#}")}}
 self.shelf.clone()
 }
 /// 목록에서 끌기가 시작됐으면 이어받는다. 고른 표시가 화면에 나온 다음 차례에 부른다.
 pub fn tow(&mut self,ctx:&egui::Context){
 if std::mem::take(&mut self.tug)&&ctx.input(|i|i.pointer.primary_down()){self.pull(ctx,drag_out::carry);}
 }
 /// 고른 항목을 끌어서 푼다. 실행 파일 확인과 암호는 끌기 전에 묻는다.
 fn pull(&mut self,ctx:&egui::Context,carry:impl FnOnce(&Arc<drag_out::Parcel>)->Result<drag_out::End>){
 if !self.enabled("선택 풀기"){return}self.note.clear();let Some(l)=self.list.clone()else{return};let cfg=self.cfg.clone();let pw=self.key.clone();
 let picks=drag_out::pick(&l,&self.sel,&cfg);if picks.is_empty(){self.note="환경설정에서 ‘제외할 확장자’로 정한 파일이라 풀지 않습니다.".into();return}
 let sel:Sel=picks.iter().cloned().collect();let names=flow::risky(&l,&sel,&cfg);
 if names.iter().any(|n|!self.cleared.contains(n)){self.risk=names;self.plan=None;self.asking=true;self.dlg="실행 파일 주의";return}
 if password::locked(&l,&sel,&pw){self.unlock(ctx,l,sel);return}
 let Some(shelf)=self.open_shelf()else{return};
 let dir=match shelf.parcel(){Ok(d)=>d,Err(e)=>{self.msg=flow::explain(&e);return}};
 let p=Arc::new(drag_out::Parcel::new(l.clone(),picks,cfg,pw.clone(),dir));
 if p.too_long(){p.discard();self.msg="폴더와 파일 이름이 너무 길어 끌어서 풀 수 없습니다.\n‘선택 풀기’를 사용하세요.".into();return}
 let r=carry(&p);self.let_go=Some(ctx.pointer_latest_pos().unwrap_or_default());ctx.request_repaint();
 if !matches!(r,Ok(drag_out::End::Dropped)){p.discard();}
 match r{
 Ok(drag_out::End::Dropped)=>self.note=format!("끌어서 풀기 완료 · {}개 항목",p.paths().len()),
 Ok(drag_out::End::Refused)=>self.note="놓은 곳에서 파일을 받지 않았습니다.".into(),
 Ok(drag_out::End::Cancelled)=>(),
 Err(e)if flow::cancelled(&e)=>self.note="작업을 취소했습니다.".into(),
 Err(e)=>{let e=password::mark(e,&l.path,&pw);if e.downcast_ref::<Ask>().is_some(){self.unlock(ctx,l,sel)}else{self.msg=flow::explain(&e)}}
 }}
 /// 암호를 묻고 맞는지 확인한다. 맞으면 이 압축파일을 여는 동안 기억한다.
 fn unlock(&mut self,ctx:&egui::Context,l:Arc<List>,sel:Sel){
 let cfg=self.cfg.clone();self.start_pw(ctx,l.path.clone(),self.key.clone(),move|j,pw|{password::need(&l,&sel,pw)?;drag_out::probe(&l,&sel,&cfg,pw,j)?;Ok(Done::Ready)});
 }
 /// 자동 풀기를 누르면 풀릴 곳. 항목이 많아도 가볍도록 바뀔 때만 다시 찾는다.
 fn auto_place(&mut self,l:&Arc<List>)->String{
 if !self.auto_at.as_ref().is_some_and(|(k,d,c,_)|Arc::ptr_eq(k,l)&&*d==self.cfg.dest&&*c==self.cfg.collision){
  let to=flow::spot(l,&Sel::new(),&self.base(l),1,&self.cfg);let p=if let [one]=&to.found[..]{one}else{&to.out};
  self.auto_at=Some((l.clone(),self.cfg.dest.clone(),self.cfg.collision,p.display().to_string()));}
 self.auto_at.as_ref().map(|a|a.3.clone()).unwrap_or_default()
 }
 fn base(&self,l:&List)->PathBuf{if self.cfg.dest.is_empty(){parent(&l.path).into()}else{PathBuf::from(&self.cfg.dest)}}
 fn add_inputs(&mut self,ui:&mut Ui){
 ui.horizontal(|ui|{if ui.button("파일 추가…").clicked(){if let Some(v)=FileDialog::new().pick_files(){self.paths.extend(v);}}
 if ui.button("폴더 추가…").clicked(){if let Some(p)=FileDialog::new().pick_folder(){self.paths.push(p);}}
 if ui.button("모두 빼기").clicked(){self.paths.clear();}});
 let mut remove=None;ScrollArea::vertical().max_height(112.).id_salt("inputs").show(ui,|ui|{
 for (i,p)in self.paths.iter().enumerate(){ui.horizontal(|ui|{if ui.small_button("빼기").clicked(){remove=Some(i)}ui.label(format!("{}   ·   {}",classify(p),p.display()));});}
 });if let Some(i)=remove{self.paths.remove(i);}
 }
 fn pack_opts(ui:&mut Ui,s:&mut Settings,adv:bool){
 ui.horizontal_wrapped(|ui|{ui.label("형식");choose(ui,"format",&mut s.format,FORMATS);});
 let k=FORMATS[s.format];if k!="tar"{ui.horizontal_wrapped(|ui|{ui.label("압축 수준");if k!="zip"&&s.level==0{s.level=2}if !matches!(k,"zip"|"7z")&&s.level>=5&&s.level<=6{s.level=4;}
 ComboBox::from_id_salt("level").selected_text(LEVELS[s.level]).show_ui(ui,|ui|{for (idx,l) in LEVELS.iter().enumerate(){if idx==0&&k!="zip"||idx>=5&&idx<=6&&!matches!(k,"zip"|"7z"){continue}ui.selectable_value(&mut s.level,idx,*l);}});
 if s.level==7{ui.label("수준");ui.add(DragValue::new(&mut s.custom).range(1..=9));}
 if adv&&k=="7z"{ui.checkbox(&mut s.solid,"솔리드 압축");}});}
 ui.horizontal(|ui|{ui.label("나눠 담기 (분할) MiB");ui.add(DragValue::new(&mut s.split).range(0..=65536));ui.label("0이면 나누지 않음");});
 // 어려운 세부 값은 환경설정 → 압축 설정에만 둔다.
 if adv{
 if matches!(k,"zip"|"7z"){ui.checkbox(&mut s.smart,"표본 압축으로 효과가 낮은 파일은 저장만 하기");}
 if k=="7z"{ui.horizontal_wrapped(|ui|{if s.level==7{choose(ui,"alg",&mut s.alg,&["LZMA2","LZMA","PPMd"]);}ui.label("사전 MB");ui.add(DragValue::new(&mut s.dict).range(1..=64));ui.label("블록 MB");ui.add(DragValue::new(&mut s.block).range(1..=1024));});}
 ui.horizontal_wrapped(|ui|{if matches!(k,"7z"|"zst"){ui.label("스레드");ui.add(DragValue::new(&mut s.threads).range(1..=16));}ui.label("메모리 목표 MB");ui.add(DragValue::new(&mut s.ram).range(64..=2048));});
 ui.checkbox(&mut s.verify,"압축 후 무결성 검사");if s.verify{ui.horizontal(|ui|{ui.label("검사 기준 MiB 이상 (0은 항상)");ui.add(DragValue::new(&mut s.verify_mb).range(0..=65536));});}
 }}

 fn settings(&mut self,ui:&mut Ui,ctx:&egui::Context){
 ui.horizontal_top(|ui|{
 let height=(ctx.screen_rect().height()-151.).clamp(192.,438.);
 let width=ui.available_width();
 let side=if width<590.{123.}else{143.};
 ui.set_height(height);
 let colors=self.colors(ctx);
 ui.vertical(|ui|{
   ui.set_width(side);
   ScrollArea::vertical().id_salt("settings navigation").max_height(height).show(ui,|ui|{
    ui.spacing_mut().item_spacing.y=3.;
    for i in [0,6,1,2,3,4,5]{
      let selected=self.page==i;
      let hot=ui.rect_contains_pointer(Rect::from_min_size(ui.cursor().min,vec2(side-8.,35.)));
      let r=ui.add_sized([side-8.,35.],Button::new(RichText::new(PREF[i]).font(if selected{look::bold(13.)}else{FontId::proportional(13.)})).fill(if selected{colors.tint}else if hot{colors.tint.gamma_multiply(0.55)}else{Color32::TRANSPARENT}).stroke(Stroke::NONE));
      if selected{ui.painter().rect_filled(Rect::from_min_size(r.rect.left_center()+vec2(1.,-9.),vec2(3.,18.)),2.,colors.accent);}
      if r.clicked(){self.page=i;}
    }
   });
 });
 ui.add(Separator::default().vertical().spacing(5.));
 ui.vertical(|ui|{
 ui.set_width((width-side-22.).max(380.));
 ui.label(RichText::new(PREF[self.page]).font(look::bold(16.)));
 ui.add_space(4.);
 let e=&mut self.edit;
 ScrollArea::vertical().max_height(height-38.).id_salt(self.page).show(ui,|ui|{match self.page{
 6=>look::themes(ui,&mut e.theme),
 // 켜고 끄는 화면 요소(폴더 트리, 상태 표시줄 등)는 보기 메뉴에만 둔다.
 0=>{ui.label("목록에 표시할 열");ui.horizontal_wrapped(|ui|{for i in 1..11{ui.checkbox(&mut e.cols[i],COLS[i]);}});
 ui.label("도구 모음에 표시할 단추");ui.horizontal_wrapped(|ui|{for i in 0..9{ui.checkbox(&mut e.toolbar_items[i],TOOLS[i]);}});
 ui.horizontal(|ui|{ui.label("한글 글꼴 크기");ui.add(DragValue::new(&mut e.font).range(12. ..=20.));});
 ui.checkbox(&mut e.close_pack,"압축 완료 창 자동 닫기");ui.checkbox(&mut e.close_unpack,"풀기 완료 창 자동 닫기");ui.checkbox(&mut e.remember,"최근 파일 보관 (최대 12개)");if ui.button("최근 파일 지우기").clicked(){e.recent.clear();}}
 1=>{ui.label("선택한 형식에서 ‘연결 프로그램’ 후보로 등록합니다. 기본 앱은 Windows에서 직접 선택합니다.");
 ui.horizontal(|ui|{if ui.button("전체 선택").clicked(){e.ext=OPEN.iter().map(|v|v.to_string()).collect();}if ui.button("전체 해제").clicked(){e.ext.clear();}});
 ui.horizontal_wrapped(|ui|{for k in OPEN{let mut on=e.ext.iter().any(|v|v==k);if ui.checkbox(&mut on,k.to_uppercase()).changed(){e.ext.retain(|v|v!=k);if on{e.ext.push(k.to_string());}}}});
 if ui.button("Windows 기본 앱 설정 열기").clicked(){let _=Command::new("explorer.exe").arg("ms-settings:defaultapps").spawn();}}
 2=>{
    ui.checkbox(&mut e.shell,"탐색기 우클릭 메뉴 등록 (현재 사용자)");
    ui.add_space(6.);
    ui.label(RichText::new("‘ONGI ZIP으로 압축하기’를 누르면").font(look::bold(14.)));
    ui.horizontal_wrapped(|ui|{
       ui.radio_value(&mut e.quick_zip,true,"설정한 형식으로 바로 압축");
       ui.radio_value(&mut e.quick_zip,false,"압축 설정 창 열기");
    });
    ui.label(if e.quick_zip{"원본 폴더에 저장합니다. 같은 이름이 있으면 번호를 붙입니다."}else{"압축 형식, 암호와 저장 위치를 직접 선택합니다."});
    ui.add_space(6.);ui.separator();
    ui.label(RichText::new("우클릭 메뉴 항목").font(look::bold(14.)));
    ui.add_enabled_ui(e.shell,|ui|{
       ui.columns(2,|cols|{
         for i in [4,5,6,7,0,1,2,3]{
           cols[if i>=4{0}else{1}].checkbox(&mut e.context[i],crate::shell::NAMES[i]);
         }
       });
    });
    ui.label("Windows 11에서는 ‘추가 옵션 표시’에서 전체 항목을 볼 수 있습니다.");
 }
 3=>{Self::pack_opts(ui,e,true);ui.checkbox(&mut e.open_pack,"우클릭 압축이 끝나면 폴더 열기");}
 4=>{field(ui,"기본 위치",&mut e.dest);if ui.button("폴더 선택…").clicked(){if let Some(p)=FileDialog::new().pick_folder(){e.dest=p.display().to_string();}}if ui.button("원본 위치 사용").clicked(){e.dest.clear();}
 ui.checkbox(&mut e.auto,"기본값으로 자동 풀기");ui.checkbox(&mut e.open,"풀기가 끝나면 폴더 열기");ui.label("이름이 같은 경우");choose(ui,"dups",&mut e.collision,&DUPS);ui.label("파일명 해석 · 적용하면 목록을 다시 읽습니다.");choose(ui,"charset",&mut e.encoding,&ENC);}
 _=>{field(ui,"경고할 확장자",&mut e.warn);field(ui,"제외할 확장자",&mut e.exclude);ui.horizontal(|ui|{ui.label("해제 용량 제한 GiB");ui.add(DragValue::new(&mut e.limit).range(1..=65536));});ui.label("실행파일 자동 실행 금지 · 위험 경로 및 연결 폴더 차단\n파일명 경고는 바이러스 검사 결과가 아닙니다.");}
 }});});});
 ui.separator();ui.horizontal(|ui|{if ui.button("기본값으로").clicked(){self.edit=Settings::default();}
 ui.with_layout(Layout::right_to_left(Align::Center),|ui|{let apply=ui.button("적용").clicked();if ui.button("취소").clicked(){self.dlg="";}
 let ok=look::primary(ui,look::palette(self.edit.theme,ctx),"확인",77.,29.).clicked();if ok||apply{let old=self.cfg.clone();let mut e=self.edit.clone();if !e.remember{e.recent.clear();}
 if let Err(err)=crate::shell::apply(&old,&e).and_then(|_|e.save()){
  let rollback=crate::shell::apply(&e,&old).err().map(|r|format!("\n탐색기 항목 복원 확인 필요 · {r}")).unwrap_or_default();
  self.msg=format!("적용 실패 · {err}{rollback}");return
 }
 self.cfg=e;if ok{self.dlg=""}
 if self.small.is_none()&&self.cfg.encoding!=old.encoding{if let Some(l)=&self.list{let path=l.path.clone();let key=self.key.clone();self.dlg="";self.reset();self.load(ctx,path,key);}}
 }});});
 }
 /// 결과나 오류 안내의 내용.
 fn message(&mut self,ui:&mut Ui,ctx:&egui::Context){
 ScrollArea::vertical().max_height(if self.small.is_some(){380.}else{ctx.screen_rect().height()*0.62}).show(ui,|ui|{ui.add(Label::new(&self.msg).selectable(true).wrap());});
 ui.separator();ui.horizontal(|ui|{if ui.button("확인").clicked(){self.msg.clear();}if ui.button("내용 복사").clicked(){ctx.copy_text(self.msg.clone())}if let Some(p)=&self.last{if ui.button("결과 폴더 열기").clicked(){open_folder(p)}}});
 }
 /// 이름이 d인 창의 내용. 큰 화면에서는 떠 있는 창에, 우클릭 작업에서는 작은 작업창에 그린다.
 fn dialog(&mut self,ui:&mut Ui,ctx:&egui::Context,d:&'static str){
 if d=="환경설정"{self.settings(ui,ctx);return}
 if d=="작업 완료"{
  let mut close=false;let colors=self.colors(ctx);
  if let Some(e)=&mut self.ended{
   ui.label(RichText::new(&e.title).font(look::bold(16.)));ui.label(&e.detail);ui.add_space(6.);
   ui.add(ProgressBar::new(1.).text("100%"));ui.label(e.folder.display().to_string());
   ui.add_space(6.);ui.separator();ui.horizontal(|ui|{
    if ui.button("폴더 열기").clicked(){open_folder(&e.folder);}ui.checkbox(&mut e.auto,"다음부터 자동으로 닫기");
    ui.with_layout(Layout::right_to_left(Align::Center),|ui|close=look::primary(ui,colors,"닫기",77.,29.).clicked());});
  }
  if close||ui.input(|i|i.key_pressed(Key::Enter)){self.dismiss(ctx);}return
 }
 ScrollArea::vertical().max_height(if self.small.is_some(){420.}else{ctx.screen_rect().height()-145.}).show(ui,|ui|{
 match d{
 "새 압축"=>{
 self.add_inputs(ui);ui.separator();Self::pack_opts(ui,&mut self.pack,false);
 ui.horizontal_wrapped(|ui|{ui.checkbox(&mut self.individual,"각각 압축");ui.checkbox(&mut self.after,"완료 후 폴더 열기");});
 let k=FORMATS[self.pack.format];if matches!(k,"zip"|"7z"){ui.horizontal(|ui|{ui.label("AES-256 암호 (선택)");ui.add(TextEdit::singleline(&mut self.pass).password(true));});}
 if self.pack.level==6{ui.label("같은 형식의 후보를 검사합니다. 큰 자료는 시간과 용량에 따라 후보 수를 제한합니다.");}
 ui.separator();ui.horizontal(|ui|{
 if ui.add_enabled(!self.paths.is_empty(),Button::new("저장 위치 선택 및 압축…")).clicked(){
 let v=self.paths.clone();let mut s=self.pack.clone();if s.level!=7{s.alg=0}
 let pw=if matches!(k,"zip"|"7z"){self.pass.clone()}else{String::new()};
 if self.individual{if let Some(dir)=FileDialog::new().pick_folder(){self.dlg="";self.back=d;self.start(ctx,move|j|{for x in v{let p=flow::free_path(&dir.join(format!("{}.{k}",leaf(&x))));create(&[x],&p,&s,&pw,j)?;}Ok(Done::Each(dir.join("결과")))})}}
 else{let name=if v.len()==1{leaf(&v[0])}else{"새 압축파일".into()};
 if let Some(p)=FileDialog::new().set_directory(parent(&v[0])).set_file_name(leaf(&flow::free_path(&parent(&v[0]).join(format!("{name}.{k}"))))).save_file(){self.pack_to(ctx,save_as(p,k));}}
 }});}
 "압축 풀기"|"선택 풀기"|"일괄 풀기"=>{
 let list=self.list.clone();let v=self.multi.clone();let sel=if d=="선택 풀기"{self.sel.clone()}else{Sel::new()};
 field(ui,"대상 폴더",&mut self.path);ui.horizontal(|ui|{if ui.button("찾아보기…").clicked(){if let Some(p)=FileDialog::new().pick_folder(){self.path=p.display().to_string();}}
 if d!="일괄 풀기"{choose(ui,"mode",&mut self.mode,&["지정 위치에 풀기","자동 풀기","파일명 폴더에 풀기"]);}});
 let out=PathBuf::from(&self.path);let mut risk=0;let mut cfg=self.cfg.clone();cfg.collision=self.collision;let mut to=flow::Spot{out:out.clone(),..Default::default()};
 if d!="일괄 풀기"{let l=list.as_ref().unwrap();to=flow::spot(l,&sel,&out,self.mode,&cfg);let p=if let [one]=&to.found[..]{one}else{&to.out};ui.label(format!("최종 위치    {}",p.display()));
 let mut bytes=0;let mut n=0;for it in l.items.iter().filter(|x|wanted(x,&sel)&&!x.dir){n+=1;bytes+=it.size;if matches_ext(&it.name,&self.cfg.warn){risk+=1;}}
 ui.label(format!("대상 {n}개    /    {}    /    실행 주의 {risk}개",human(bytes)));}
 else{ui.label(format!("{}개 묶음 · 각각 이름 폴더에 풀기",v.len()));}
 ui.horizontal(|ui|{ui.label("이름 충돌");choose(ui,"collision",&mut self.collision,&DUPS);ui.checkbox(&mut self.after,"완료 후 열기");});
 ui.horizontal(|ui|{ui.label("암호 (필요한 경우)");ui.add(TextEdit::singleline(&mut self.pass).password(true));});
 if ui.add_enabled(!self.path.is_empty(),Button::new("압축 풀기")).clicked(){
 self.dlg="";let batch=d=="일괄 풀기";
 self.unpack(ctx,Plan{list:if batch{None}else{list},files:if batch{v}else{vec![]},sel,cfg,pw:self.pass.clone(),..Default::default()}.at(to));}}
 "실행 파일 주의"=>{ui.label("열면 실행될 수 있는 파일이 들어 있습니다. 보낸 사람을 믿을 수 있을 때만 푸세요.");
 for n in self.risk.iter().take(8){ui.label(format!("·  {n}"));}if self.risk.len()>8{ui.label(format!("외 {}개",self.risk.len()-8));}
 if ui.button(if self.asking{"확인했습니다"}else{"그대로 풀기"}).clicked(){self.approve(ctx);}
 if self.asking{ui.label("확인한 뒤 다시 끌어다 놓으면 풀립니다.");}}
 "암호로 열기"=>if let Some(r)=&mut self.pending{ui.label(&r.note);
 if r.skip.is_some(){ui.label("취소하면 암호가 걸린 파일만 빼고 끝냅니다.");}
 let e=ui.add(TextEdit::singleline(&mut self.pass).password(true).hint_text("암호"));if std::mem::take(&mut r.focus){e.request_focus();}
 let enter=e.lost_focus()&&ui.input(|i|i.key_pressed(Key::Enter));
 if (ui.add_enabled(!self.pass.is_empty(),Button::new("확인")).clicked()||enter)&&!self.pass.is_empty(){self.retry(ctx);}}
 "최근 파일"=>{for p in self.cfg.recent.clone(){if ui.button(p.display().to_string()).clicked(){self.dlg="";self.load(ctx,p,String::new());}}}
 "압축 형식 변환"=>{ui.label("기존 파일을 유지하고 새 파일에 저장합니다. 암호화된 파일은 변환할 수 없습니다.");let mut format=self.pack.format.min(4);choose(ui,"convert",&mut format,&FORMATS[..5]);self.pack.format=format;
 let l=self.list.clone().unwrap();if ui.add_enabled(self.key.is_empty()&&l.items.iter().all(|x|x.attr!="암호화"),Button::new("새 사본으로 변환…")).clicked(){let k=FORMATS[format];if let Some(out)=FileDialog::new().set_file_name(format!("{}-변환.{k}",stem(&l.path))).save_file(){let out=save_as(out,k);let mut s=self.cfg.clone();s.exclude.clear();s.split=0;self.dlg="";self.start(ctx,move|j|{let dir=tempfile::tempdir_in(parent(&out))?;extract(&l,dir.path(),&Sel::new(),&s,"",j)?;let v=fs::read_dir(dir.path())?.map(|f|f.map(|e|e.path())).collect::<std::io::Result<Vec<_>>>()?;let msg=create(&v,&out,&s,"",j)?;Ok(Done::Packed(out,String::new(),msg))})}}}
 _=>{if d=="파일 추가"{self.add_inputs(ui)}else if d=="파일 삭제"{ui.label(format!("선택 항목 {}개를 제외한 새 사본을 만듭니다.",self.sel.len()));}else{field(ui,d,&mut self.path);}
 ui.label("기존 ZIP을 보존하며 새 파일로 저장합니다.");
 if ui.add_enabled(d!="파일 추가"||!self.paths.is_empty(),Button::new("사본 저장…")).clicked(){
 let l=self.list.clone().unwrap();if let Some(out)=FileDialog::new().set_file_name(format!("{}-수정.zip",stem(&l.path))).save_file(){let out=save_as(out,"zip");let s=self.cfg.clone();let old=self.sel.first().cloned().unwrap_or_default();let new=self.path.clone();let add=self.paths.clone();let remove=if d=="파일 삭제"{self.sel.clone()}else{Sel::new()};self.dlg="";self.back=d;
 self.start(ctx,move|j|{let note=if d=="압축파일 설명 편집"{&new}else{&l.comment};let r=if d=="이름 바꾸기"{Some((old.as_str(),new.as_str()))}else{None};let msg=rewrite(&l,&out,&remove,r,&add,note,&s,j)?;Ok(Done::Packed(out,String::new(),msg))});}}}
 }
 });ui.separator();if ui.button("취소").clicked(){self.dismiss(ctx);}
 }
 fn dialogs(&mut self,ctx:&egui::Context){
 if let Some(t)=&mut self.task{
 if !t.hidden{Window::new("작업 진행").id(Id::new("job")).collapsible(false).default_width(520.).anchor(Align2::CENTER_CENTER,Vec2::ZERO).show(ctx,|ui|{
 let mut p=t.j.lock().unwrap();let elapsed=t.start.elapsed().as_secs_f64();let speed=(p.done as f64/elapsed.max(0.001))as u64;
 ui.strong(&p.title);ui.label(&p.detail);ui.label(&p.file);
 ui.label(if p.total>0{format!("완료 {} / {}개   ·   {} / {}",p.n,p.count,human(p.done),human(p.total))}else{format!("완료 {} / {}개",p.n,p.count)});
 if let Some(v)=p.part(){ui.add(ProgressBar::new(v).show_percentage());}else{ui.spinner();}
 if p.size>0{ui.add(ProgressBar::new((p.current as f32/p.size as f32).min(1.)).text("현재 파일"));}
 ui.label(format!("경과 {:.1}초   ·   {}/초   ·   남은 시간 {}",elapsed,human(speed),if p.total>p.done&&speed>0{format!("약 {}초",(p.total-p.done)/speed)}else{"계산 중".to_owned()}));
 if p.output>0{ui.label(format!("기록 {}   ·   현재 절감 {}",human(p.output),ratio(p.done,p.output)));}
 ui.horizontal(|ui|{if ui.button(if p.pause{"계속"}else{"일시정지"}).clicked(){p.pause=!p.pause;}if ui.button("취소").clicked(){p.cancel=true;p.pause=false;}if ui.button("백그라운드 실행").clicked(){t.hidden=true;}ui.checkbox(&mut self.after,"완료 후 폴더 열기");});});}return}
 if !self.msg.is_empty(){let mut open=true;Window::new("ONGI ZIP").open(&mut open).collapsible(false).default_width(515.).anchor(Align2::CENTER_CENTER,Vec2::ZERO).show(ctx,|ui|{
self.message(ui,ctx);});if !open{self.msg.clear()}return}
 let d=self.dlg;if d.is_empty(){return}let mut shown=true;
 Window::new(d).resizable(false).collapsible(false).open(&mut shown).anchor(Align2::CENTER_CENTER,Vec2::ZERO).default_width((if d=="환경설정"{720.0_f32}else{570.0_f32}).min(ctx.screen_rect().width()-60.)).default_height(ctx.screen_rect().height()-116.).show(ctx,|ui|{
 self.dialog(ui,ctx,d);
 });if !shown&&!self.dlg.is_empty(){self.dismiss(ctx);}
 }

 fn prepare(&mut self){
 if !self.init{self.init=true;self.fresh=true;self.cfg=Settings::load();
 std::thread::spawn(||open_item::sweep(&open_item::home(),open_item::RECENT));}
 }
 /// 묻지 않고 바로 하는 우클릭 작업은 창이 준비되는 동안 미리 시작한다. 창을 띄우지 못했을 때 멈출 수 있게 작업을 돌려준다.
 pub fn head_start(&mut self)->Option<Job>{
 if !matches!(self.launch.as_ref()?.0.as_str(),"--zip"|"--quick"|"--7z"|"--each"|"--new"|"--here"|"--auto"|"--named")||self.small.is_none(){return None}
 self.prepare();let ctx=egui::Context::default();let (flag,v)=self.launch.take()?;self.open_with(&ctx,&flag,v);
 // 금방 끝날 작업이면 창을 준비하느라 더 걸리지 않게 조금 기다려 본다. 오래 걸릴 것 같으면 바로 창을 띄운다.
 let start=Instant::now();while self.task.as_ref().is_some_and(|t|soon(&t.j.lock().unwrap(),start.elapsed())){std::thread::sleep(Duration::from_millis(1));self.poll(&ctx);}
 self.task.as_ref().map(|t|t.j.clone())
 }
 /// 미리 시작한 작업이 벌써 끝났고 물을 것도 보여 줄 것도 없으면 창을 띄울 필요가 없다.
 pub fn over(&mut self)->bool{
 if self.small.is_none()||self.launch.is_some()||!self.init{return false}
 self.poll(&egui::Context::default());self.task.is_none()&&self.dlg.is_empty()&&self.msg.is_empty()
 }
 pub fn draw(&mut self,ctx:&egui::Context){
 self.prepare();let _=self.wake.set(ctx.clone());
 if let Some((flag,v))=self.launch.take(){self.open_with(ctx,&flag,v);}
 self.poll(ctx);
 look::style(ctx,self.colors(ctx),self.cfg.font);
 if self.small.is_some(){if std::mem::take(&mut self.fresh){ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if self.cfg.top{WindowLevel::AlwaysOnTop}else{WindowLevel::Normal}));}self.small_draw(ctx);return}
 let title=format!("ONGI ZIP     {}",self.list.as_ref().map(|l|format!("—   {}",leaf(&l.path))).unwrap_or_default());
 let tag=format!("{title} {}",self.cfg.top);if self.title!=tag{self.title=tag;ctx.send_viewport_cmd(ViewportCommand::Title(title));if !std::env::args_os().any(|a|a=="--screenshot"){ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if self.cfg.top{WindowLevel::AlwaysOnTop}else{WindowLevel::Normal}));}}
 if self.task.is_some()&&ctx.input(|i|i.viewport().close_requested()){ctx.send_viewport_cmd(ViewportCommand::CancelClose);if let Some(t)=&mut self.task{t.j.lock().unwrap().cancel=true;t.hidden=false;}}
 if self.task.is_none()&&self.dlg.is_empty()&&self.msg.is_empty(){
 // 입력 중에는 글자 편집과 겹치지 않는 F1~F8만 받는다.
 let typing=ctx.wants_keyboard_input();for &(a,key,ctrl,shift,_)in KEYS{if typing&&!(Key::F1..=Key::F8).contains(&key){continue}if ctx.input(|i|i.key_pressed(key)&&i.modifiers.command==ctrl&&i.modifiers.shift==shift&&!i.modifiers.alt){self.command(ctx,a);break}}
 let paths:Vec<_>=ctx.input(|i|i.raw.dropped_files.iter().filter_map(|f|f.path.clone()).collect());
 if !paths.is_empty(){if paths.len()==1&&paths[0].is_file()&&OPEN.contains(&kind(&paths[0]).as_str()){self.load(ctx,paths[0].clone(),String::new());}else if self.enabled("파일 추가"){self.command(ctx,"파일 추가");self.paths=paths;}else{self.show_new(paths);}}
 }
 if ctx.input(|i|i.key_pressed(Key::Escape)){if !self.msg.is_empty(){self.msg.clear()}else if self.task.is_none(){if self.dlg.is_empty(){self.query.clear();}self.dismiss(ctx);}}
 self.main_ui(ctx);self.dialogs(ctx);
 }
}

#[cfg(debug_assertions)]
impl Screen{
 pub fn inspect_frame(&mut self,ctx:&egui::Context,n:u32){
 let root=Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("_trash_pending");
 if n==2||n==32{
 let path=root.join(if n==2{"ALZip-REA-20261220-201552/trial-zip-1.zip"}else{"Bandizip-REA-20261220-201014/zip5-1.zip"});
 self.cfg=Settings::default();self.accept(scan(&path,&self.cfg,"",&job()).unwrap(),String::new());
 self.folder="sample".into();self.sel=Sel::from(["sample/문서".to_owned()]);}
 match n{
 17=>{self.query="자료".into();self.sel.clear();self.command(ctx,"전체 선택");}
 47=>{self.command(ctx,"환경설정");}
 62=>{self.page=4;ctx.set_zoom_factor(1.25);}
 77=>{self.dlg="";ctx.set_zoom_factor(1.5);self.command(ctx,"선택 풀기");}
 92=>{self.dlg="";self.cfg.theme=2;ctx.set_zoom_factor(1.0);self.command(ctx,"새 압축");self.paths=vec![root.join("Bandizip-REA-20261220-201014/sample")];}
 107=>{self.dlg="";self.cfg.theme=1;self.folder="sample/문서".into();self.sel.clear();}
 _=>()}
 }
}

#[cfg(debug_assertions)]
pub(crate) fn check_rows(path:&Path,j:&Job)->Result<()>{
 let mut screen=Screen::default();screen.cfg=Settings::default();
 let is_ko=leaf(path).starts_with("zip5");
 for code in if is_ko{vec![0,1]}else{vec![0]}{
  screen.cfg.encoding=code;let list=scan(path,&screen.cfg,"",j)?;
  screen.accept(list,String::new());screen.folder="sample".into();
  let rows=screen.rows();
  ensure!(screen.tree.contains("sample/문서")&&rows.iter().any(|r|r.name=="sample/빈 폴더"&&r.dir));
  ensure!(rows.iter().any(|r|r.name=="sample/비어있음.txt"&&!r.dir&&r.size==0));
  screen.query="자료 ".into();let hits=screen.rows();ensure!(hits.len()==8&&hits.iter().all(|r|r.name.starts_with("sample/문서/자료 ")));
  screen.sel=Sel::from(["sample/문서".to_owned()]);ensure!(screen.enabled("선택 풀기"));
  let ctx=egui::Context::default();
  screen.cfg.dest="D:\\시험 위치".into();screen.cfg.collision=1;screen.cfg.open=true;
  screen.command(&ctx,"선택 풀기");ensure!(screen.dlg=="선택 풀기" && screen.path==screen.cfg.dest && screen.collision==1 && screen.after);screen.dlg="";
  ensure!(screen.direct("자동 풀기")==Some(1)&&screen.direct("선택 풀기").is_none());
  for (index,&page) in PREF.iter().enumerate(){
   screen.command(&ctx,page);ensure!(screen.dlg=="환경설정" && screen.page==index, "설정 연결 오류 {page}");
   screen.edit.status=false;screen.dlg="";ensure!(screen.cfg.status);
  }
  screen.command(&ctx,"환경설정");ensure!(screen.edit.status);screen.dlg="";
  screen.sel.clear();ensure!(!screen.enabled("선택 풀기")&&!screen.enabled("파일 삭제"));
  screen.cfg=Settings::default();
 }
 Ok(())
}

#[cfg(test)]
#[path="flow_tests.rs"]
mod flow_tests;

#[cfg(test)]
#[path="preview_test.rs"]
mod preview_test;
#[cfg(test)]
#[path="menu_tests.rs"]
mod menu_tests;
#[cfg(test)]
#[path="drag_tests.rs"]
mod drag_tests;
#[cfg(test)]
#[path="ease_tests.rs"]
mod ease_tests;
