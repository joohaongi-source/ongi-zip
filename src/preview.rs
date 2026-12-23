use eframe::egui::{self,*};
use crate::engine::*;
use crate::appearance as look;
use std::{path::{Path,PathBuf},sync::{Arc,mpsc},collections::{BTreeSet},time::{Instant,Duration},process::Command,fs,io::Read};
use anyhow::{Result,ensure};
use rfd::FileDialog;
const TOOLS:[&str;10]=["새 압축","열기","압축 풀기","자동 풀기","선택 풀기","파일 추가","파일 삭제","압축파일 검사","찾기","환경설정"];
const MENUS:[(&str,&str);7]=[
 ("파일","열기|최근 파일|새 압축|압축파일 닫기|다른 이름으로 저장|압축파일 삭제|저장 폴더 열기|-|압축파일 검사|악성코드 검사|압축 풀기|여기 풀기|자동 풀기|이름 폴더에 풀기|-|새 창|종료"),
 ("편집","이름 바꾸기|파일 추가|파일 삭제|압축파일 설명 편집|-|파일 복사|파일 붙여넣기|파일 경로 복사|전체 선택|선택 반전"),
 ("찾기","찾기|다음 찾기|확장자별 검색|크기별 검색|날짜별 검색"),
 ("설정","환경설정|테마|파일 연결|탐색기 메뉴|압축하기|압축 풀기 설정|보안 설정|단축키 안내|설정 초기화"),
 ("보기","시작 화면|폴더 트리|압축파일 설명|이미지 미리보기|상태 표시줄|도구 모음|도구 모음 설정|하위 파일 함께 보기|칼럼 설정|항상 위에 표시|-|라이트 모드|다크 모드|Windows 테마"),
 ("도구","손상된 압축파일 복구|압축파일 검사|압축 형식 변환|분할 압축|분할 파일 합치기|일괄 풀기|압축 성능 테스트|파일 해시값 확인"),
 ("도움말","프로그램 정보|사용 설명서|단축키 안내|설치 폴더 열기|업데이트 확인|오픈소스 라이선스")];
const PREF:[&str;7]=["보기 설정","파일 연결","탐색기 메뉴","압축하기","압축 풀기 설정","보안 설정","테마"];
const KEYS:&[(&str,Key,bool,bool,&str)]=&[
 ("열기",Key::O,true,false,"Ctrl+O"),("새 압축",Key::N,true,false,"Ctrl+N"),("새 창",Key::N,true,true,"Ctrl+Shift+N"),("압축파일 검사",Key::T,true,false,"Ctrl+T"),("압축 풀기",Key::E,true,false,"Ctrl+E"),("종료",Key::W,true,false,"Ctrl+W"),("찾기",Key::F,true,false,"Ctrl+F"),("다음 찾기",Key::F3,false,false,"F3"),("압축파일 닫기",Key::F4,false,false,"F4"),("환경설정",Key::F5,false,false,"F5"),("시작 화면",Key::F6,false,false,"F6"),("폴더 트리",Key::F7,false,false,"F7"),("압축파일 설명",Key::F8,false,false,"F8"),("파일 추가",Key::Insert,false,false,"Insert"),("파일 삭제",Key::Delete,false,false,"Delete"),("이름 바꾸기",Key::F2,false,false,"F2"),("프로그램 정보",Key::F1,false,false,"F1"),("전체 선택",Key::A,true,false,"Ctrl+A"),("압축파일 설명 편집",Key::M,true,true,"Ctrl+Shift+M")];
const DUPS:[&str;3]=["둘 다 보관","건너뛰기","백업 후 덮어쓰기"];
const ENC:[&str;5]=["자동 · UTF-8 / CP949","한국어 CP949","일본어 Shift-JIS","중국어 GBK","ZIP 기본 해석"];
type Sel=BTreeSet<String>;
enum Done{QuickZip,Opened(List,String),Message(String),Packed(PathBuf,String,String),Extracted(PathBuf,String),Estimate(String),Image(String,ColorImage)}
struct Task{rx:mpsc::Receiver<Result<Done>>,j:Job,start:Instant,hidden:bool}
#[derive(Default)]
pub struct Screen{
 cfg:Settings,edit:Settings,pack:Settings,init:bool,list:Option<Arc<List>>,folder:String,sel:Sel,tree:Sel,query:String,filter:usize,focus:bool,
 dlg:&'static str,msg:String,page:usize,task:Option<Task>,paths:Vec<PathBuf>,path:String,pass:String,key:String,mode:usize,collision:usize,confirm:bool,after:bool,analysis:String,individual:bool,
 texture:Option<(String,TextureHandle)>,pending:Option<PathBuf>,action:String,sort:usize,reverse:bool,multi:Vec<PathBuf>,last:Option<PathBuf>,title:String,advanced:bool,
}
fn choose(ui:&mut Ui,id:&str,value:&mut usize,labels:&[&str]){
 *value=(*value).min(labels.len()-1);
 ComboBox::from_id_salt(id).selected_text(labels[*value]).width(164.).show_ui(ui,|ui|{for (i,t) in labels.iter().enumerate(){ui.selectable_value(value,i,*t);}});
}
fn field(ui:&mut Ui,s:&str,v:&mut String){ui.horizontal(|ui|{ui.label(s);ui.add(TextEdit::singleline(v).desired_width(ui.available_width()));});}
fn open_folder(p:&Path){if p.is_dir(){let _=Command::new("explorer.exe").arg(p).spawn();}}
fn dialog()->FileDialog{FileDialog::new().add_filter("압축파일",OPEN).add_filter("모든 파일",&["*"])}
fn short(n:&str)->&str{n.rsplit('/').next().unwrap_or(n)}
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
impl Screen{
 fn start(&mut self,ctx:&egui::Context,work:impl FnOnce(&Job)->Result<Done>+Send+'static){
 if self.task.is_some(){return}let j=job();let c=j.clone();let ctx=ctx.clone();let(tx,rx)=mpsc::channel();
 std::thread::spawn(move||{let r=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||work(&c))).unwrap_or_else(|_|Err(anyhow::anyhow!("작업 처리 오류 · 원본을 확인하세요")));let _=tx.send(r);ctx.request_repaint();});
 self.task=Some(Task{rx,j,start:Instant::now(),hidden:false});
 }
 fn save(&mut self){if let Err(e)=self.cfg.save(){self.msg=format!("설정 저장 실패 · {e}");}}
 fn reset(&mut self){self.list=None;self.folder.clear();self.tree.clear();self.sel.clear();self.query.clear();self.key.clear();self.texture=None;}
 fn load(&mut self,ctx:&egui::Context,p:PathBuf,pw:String){
 if kind(&p)=="001"{self.dlg="";self.paths=vec![p];self.command(ctx,"분할 파일 합치기");return}
 self.pending=Some(p.clone());let s=self.cfg.clone();self.start(ctx,move|j|Ok(Done::Opened(scan(&p,&s,&pw,j)?,pw)));
 }
 fn accept(&mut self,l:List,pw:String){
 self.reset();self.pending=None;self.key=pw;
 for it in &l.items{for(i,_)in it.name.match_indices('/'){self.tree.insert(it.name[..i].to_owned());}if it.dir{self.tree.insert(it.name.clone());}}
 if self.cfg.remember{self.cfg.recent.retain(|p|*p!=l.path);self.cfg.recent.insert(0,l.path.clone());self.cfg.recent.truncate(12);self.save();}
 self.list=Some(Arc::new(l));
 }
 fn poll(&mut self,ctx:&egui::Context){
 let Some(t)=&self.task else{return};let Ok(r)=t.rx.try_recv()else{ctx.request_repaint_after(Duration::from_millis(100));return};self.task=None;
 match r{
 Ok(Done::Opened(l,pw))=>{self.accept(l,pw);self.dlg="";let a=std::mem::take(&mut self.action);if !a.is_empty(){self.command(ctx,&a)}}
 Ok(Done::QuickZip)=>ctx.send_viewport_cmd(ViewportCommand::Close),
 Ok(Done::Message(x))=>self.msg=x,
 Ok(Done::Packed(p,pw,x))=>{self.last=Some(parent(&p).into());if self.after{open_folder(parent(&p))}if !self.cfg.close_pack{self.msg=x;}self.load(ctx,p,pw)}
 Ok(Done::Extracted(p,x))=>{self.last=Some(p.clone());if self.after{open_folder(&p)}if !self.cfg.close_unpack{self.msg=x;}}
 Ok(Done::Estimate(x))=>self.analysis=x,
 Ok(Done::Image(name,img))=>self.texture=Some((name,ctx.load_texture("사진",img,TextureOptions::LINEAR))),
 Err(e)=>{self.msg=format!("작업을 마치지 못했습니다.\n{e:#}");if self.pending.as_ref().is_some_and(|p|kind(p)=="7z"){self.dlg="암호로 열기";self.pass.clear();}else{self.pending=None;self.action.clear();}}
 }}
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
 "압축파일 삭제"|"악성코드 검사"|"파일 복사"|"파일 붙여넣기"|"손상된 압축파일 복구"|"업데이트 확인"=>false,
 "파일 추가"|"압축파일 설명 편집"=>edit,"파일 삭제"=>edit&&!self.sel.is_empty(),"이름 바꾸기"=>edit&&self.sel.len()==1,
 "선택 풀기"|"파일 경로 복사"=>!self.sel.is_empty(),"최근 파일"=>!self.cfg.recent.is_empty(),
 "압축파일 닫기"|"다른 이름으로 저장"|"저장 폴더 열기"|"압축 풀기"|"자동 풀기"|"이름 폴더에 풀기"|"여기 풀기"|"찾기"|"다음 찾기"|"전체 선택"|"선택 반전"|"확장자별 검색"|"크기별 검색"|"날짜별 검색"|"압축 형식 변환"=>self.list.is_some(),_=>true}
 }
 fn show_new(&mut self,v:Vec<PathBuf>){self.paths=v;self.pack=self.cfg.clone();self.advanced=false;self.pass.clear();self.analysis.clear();self.path.clear();self.individual=false;self.after=false;self.dlg="새 압축";}
 fn command(&mut self,ctx:&egui::Context,a:&str){
 if !self.enabled(a){return}let l=self.list.clone();let cfg=self.cfg.clone();let pw=self.key.clone();
 match a{
 "열기"=>if let Some(p)=dialog().pick_file(){self.load(ctx,p,String::new())},
 "새 압축"=>self.show_new(vec![]),
 "최근 파일"=>self.dlg="최근 파일",
 "시작 화면"|"압축파일 닫기"=>self.reset(),
 "새 창"=>{if let Ok(p)=std::env::current_exe(){let _=Command::new(p).spawn();}},
 "종료"=>ctx.send_viewport_cmd(ViewportCommand::Close),
 "저장 폴더 열기"=>open_folder(parent(&l.unwrap().path)),
 "설치 폴더 열기"=>if let Ok(p)=std::env::current_exe(){open_folder(parent(&p))},
 "다른 이름으로 저장"=>{let l=l.unwrap();if let Some(p)=FileDialog::new().set_file_name(leaf(&l.path)).save_file(){self.start(ctx,move|_|{let mut t=tempfile::NamedTempFile::new_in(parent(&p))?;std::io::copy(&mut fs::File::open(&l.path)?,&mut t)?;t.persist_noclobber(&p)?;Ok(Done::Message(format!("저장 완료\n{}",p.display())))})}},
 "압축 풀기"|"자동 풀기"|"여기 풀기"|"이름 폴더에 풀기"|"선택 풀기"=>{let l=l.unwrap();self.path=if cfg.dest.is_empty()||a=="여기 풀기"{parent(&l.path).display().to_string()}else{cfg.dest.clone()};self.after=cfg.open;self.pass=pw;self.mode=match a{"자동 풀기"=>1,"이름 폴더에 풀기"=>2,"여기 풀기"=>0,_=>cfg.auto as usize};self.confirm=false;self.collision=cfg.collision;self.dlg=if a=="선택 풀기"{"선택 풀기"}else{"압축 풀기"};},
 "압축파일 검사"=>if let Some(l)=l{
    self.start(ctx,move|j|{
       if let Err(e)=verify(&l,&cfg,&pw,j){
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
 "분할 파일 합치기"=>{let p=if self.paths.first().is_some_and(|x|kind(x)=="001"){self.paths.remove(0)}else if let Some(p)=FileDialog::new().add_filter("첫 조각",&["001"]).pick_file(){p}else{return};if let Some(out)=FileDialog::new().set_file_name(stem(&p)).save_file(){self.start(ctx,move|j|Ok(Done::Message(join_file(&p,&out,j)?))) }},
 "분할 압축"=>{self.show_new(vec![]);self.advanced=true;self.pack.split=100;},
 "일괄 풀기"=>if let Some(v)=dialog().pick_files(){self.multi=v;self.dlg="일괄 풀기";self.confirm=false;self.collision=cfg.collision;self.after=cfg.open;self.path=cfg.dest.clone();self.pass.clear();},
 "압축 형식 변환"=>{self.pack=cfg;self.pass=self.key.clone();self.dlg="압축 형식 변환";},
 "이름 바꾸기"|"압축파일 설명 편집"|"파일 삭제"|"파일 추가"=>{self.paths.clear();self.path=if a=="이름 바꾸기"{self.sel.first().unwrap().clone()}else{l.unwrap().comment.clone()};self.dlg=match a{"이름 바꾸기"=>"이름 바꾸기","압축파일 설명 편집"=>"압축파일 설명 편집","파일 추가"=>"파일 추가",_=>"파일 삭제"};}
 "파일 경로 복사"=>ctx.copy_text(self.sel.iter().cloned().collect::<Vec<_>>().join("\r\n")),
 "전체 선택"|"선택 반전"=>self.sel=self.rows().into_iter().map(|x|x.name).filter(|x|a=="전체 선택"||!self.sel.contains(x)).collect(),
 "찾기"|"확장자별 검색"|"날짜별 검색"|"크기별 검색"=>{self.focus=true;self.query.clear();self.filter=match a{"확장자별 검색"=>1,"크기별 검색"=>2,"날짜별 검색"=>3,_=>0};}
 "다음 찾기"=>{let v=self.rows();if !v.is_empty(){let i=v.iter().position(|x|self.sel.contains(&x.name)).map_or(0,|i|(i+1)%v.len());self.sel=Sel::from([v[i].name.clone()]);}},
 "프로그램 정보"=>self.msg=format!("ONGI ZIP  {}   ·   온기집\nWindows x64  /  개인·기업·학교·공공기관 무료\n광고·계정·자동 업로드 없음",env!("CARGO_PKG_VERSION")),
 "단축키 안내"=>self.msg=KEYS.iter().map(|(t,_,_,_,k)|format!("{k}     {t}")).collect::<Vec<_>>().join("\n"),
 "사용 설명서"=>self.msg=include_str!("../사용 설명서.md").into(),
 "오픈소스 라이선스"=>self.msg=include_str!("../라이선스.md").into(),
 "폴더 트리"|"압축파일 설명"|"이미지 미리보기"|"상태 표시줄"|"도구 모음"|"하위 파일 함께 보기"|"항상 위에 표시"|"다크 모드"|"라이트 모드"|"Windows 테마"=>{
 let c=&mut self.cfg;match a{"폴더 트리"=>c.tree=!c.tree,"압축파일 설명"=>c.comment=!c.comment,"이미지 미리보기"=>c.right=!c.right,"상태 표시줄"=>c.status=!c.status,"도구 모음"=>c.toolbar=!c.toolbar,"하위 파일 함께 보기"=>c.flat=!c.flat,"항상 위에 표시"=>c.top=!c.top,"다크 모드"=>c.theme=2,"라이트 모드"=>c.theme=1,_=>c.theme=0}self.save();}
 _=>{self.page=PREF.iter().position(|t|*t==a).unwrap_or(0);self.edit=if a=="설정 초기화"{Settings::default()}else{cfg};self.dlg="환경설정";}
 }}

 fn colors(&self,ctx:&egui::Context)->look::Palette{
    let id=if self.dlg=="환경설정"{self.edit.theme}else{self.cfg.theme};
    look::palette(id,ctx)
 }
 fn menu(&self,ui:&mut Ui,index:usize,cmd:&mut Option<String>){
    let (name,entries)=MENUS[index];
    ui.menu_button(RichText::new(name).size(14.),|ui|{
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
            "하위 파일 함께 보기"=>self.cfg.flat,"Windows 테마"=>self.cfg.theme==0,
            "라이트 모드"=>self.cfg.theme==1,"다크 모드"=>self.cfg.theme==2,_=>false
         };
         let row=ui.add_enabled(enabled,Button::new(format!("{mark}{a}")).shortcut_text(key).frame(false));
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
    });
 }
 fn main_ui(&mut self,ctx:&egui::Context){
 let colors=self.colors(ctx);
 let look::Palette{ink,accent,surface:back,panel,dim,line,..}=colors;
 let pad=|c|Frame::new().fill(c).inner_margin(Margin::symmetric(12,8));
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
       for i in 0..6{self.menu(ui,i,&mut cmd);}
       ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
         self.menu(ui,6,&mut cmd);
         if self.cfg.toolbar&&self.cfg.toolbar_items[9]&&ui.button(RichText::new("환경설정").size(14.)).on_hover_text("F5").clicked(){cmd=Some("환경설정".into());}
         if ui.button(RichText::new("테마").size(14.)).clicked(){cmd=Some("테마".into());}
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
 if self.cfg.status||self.task.is_some(){TopBottomPanel::bottom("status").frame(pad(colors.bar)).show(ctx,|ui|{if modal{ui.disable();}ui.horizontal_wrapped(|ui|{
 if let Some(l)=&l{let n=l.items.iter().filter(|x|!x.dir).count();ui.label(format!("파일 {n}개   ·   선택 {}개     원본 {}     압축 {}     절감 {}",self.sel.len(),human(l.total),human(l.packed),ratio(l.total,l.packed)));}
 else{ui.colored_label(dim,"열린 압축파일 없음");}
 ui.with_layout(Layout::right_to_left(Align::Center),|ui|{if let Some(t)=&mut self.task{let title=t.j.lock().unwrap().title.clone();if ui.button(format!("{title}   작업 보기")).clicked(){t.hidden=false}}else if l.is_some(){ui.colored_label(dim,"준비");}else{ui.colored_label(dim,RichText::new("Ctrl+O  열기       Ctrl+N  새 압축       F5  환경설정").size(13.));}});});});}
 if let Some(l)=&l{
 if self.cfg.comment{TopBottomPanel::bottom("comment").frame(pad(panel)).show(ctx,|ui|{if modal{ui.disable();}ui.label(format!("설명   {}",l.comment));});}
 if self.cfg.tree{SidePanel::left("folders").resizable(true).default_width(195.).width_range(135. ..=320.).frame(pad(panel)).show(ctx,|ui|{if modal{ui.disable();}
 ui.label(RichText::new("폴더").font(look::bold(14.)));ui.separator();ScrollArea::both().show(ui,|ui|{
 if ui.selectable_label(self.folder.is_empty(),leaf(&l.path)).clicked(){self.folder.clear();self.query.clear();self.sel.clear();}
 for name in &self.tree{ui.horizontal(|ui|{ui.add_space((name.matches('/').count() as f32*13.).min(110.));icon(ui,10,accent);
 let r=ui.selectable_label(self.folder==*name,short(name));if r.clicked(){self.folder=name.clone();self.query.clear();self.sel=Sel::from([name.clone()]);}});}
 });});}
 if self.cfg.right&&ctx.screen_rect().width()>945.{SidePanel::right("info").resizable(true).default_width(224.).frame(pad(panel)).show(ctx,|ui|{if modal{ui.disable();}
 ui.label(RichText::new("파일 정보").font(look::bold(14.)));ui.separator();
 let selected=self.sel.first().cloned();if let Some(name)=selected.as_ref(){ui.label(RichText::new(short(name)).strong());
 if self.tree.contains(name){let group:Vec<_>=l.items.iter().filter(|x|!x.dir&&wanted(x,&Sel::from([name.clone()]))).collect();ui.label(format!("폴더 · 파일 {}개\n원본 {}",group.len(),human(group.iter().map(|x|x.size).sum())));}else if let Some(it)=l.items.iter().find(|x|x.name==*name){ui.label(format!("원본  {}\n압축  {}\n방식  {}\nCRC  {}\n{}",human(it.size),it.packed.map(human).unwrap_or("—".into()),it.method,it.crc,it.date));
 if image_file(name)&&!it.dir{if let Some((_,tex))=self.texture.as_ref().filter(|(n,_)|n==name){ui.add(egui::Image::new(tex).max_width(ui.available_width()).max_height(260.).maintain_aspect_ratio(true));}
 else if ui.add_enabled(self.task.is_none()&&it.size<32<<20,Button::new("이미지 미리보기")).clicked(){let l=l.clone();let name=name.clone();let s=self.cfg.clone();let pw=self.key.clone();
 self.start(ctx,move|j|{ensure!(l.total<=s.limit<<30,"용량 한도 초과");let mut v=Vec::new();visit(&l,&s,&pw,&Sel::from([name.clone()]),j,|_,r|{r.take(32<<20).read_to_end(&mut v)?;Ok(())})?;
 let mut reader=image::ImageReader::new(std::io::Cursor::new(v)).with_guessed_format()?;let mut lim=image::Limits::default();lim.max_image_width=Some(12000);lim.max_image_height=Some(12000);lim.max_alloc=Some(160<<20);reader.limits(lim);let im=reader.decode()?.thumbnail(540,540).to_rgba8();
 Ok(Done::Image(name,ColorImage::from_rgba_unmultiplied([im.width()as usize,im.height()as usize],im.as_raw())))})}}
 }else{ui.label("폴더");}ui.separator();ui.label(name);}
 else{ui.colored_label(dim,"목록에서 파일을 선택하세요.");}
 ui.add_space(18.);ui.separator();ui.label(RichText::new("자동 풀기 위치").font(look::bold(13.)));ui.label(destination(l,&self.base(l),1).display().to_string());
 });}
 }
 CentralPanel::default().frame(if l.is_none(){Frame::new().fill(colors.canvas)}else{pad(back)}).show(ctx,|ui|{if modal{ui.disable();}
 if l.is_none(){look::welcome(ui,colors,&mut cmd);return}
 let rows=self.rows();let mut widths=[190.,90.,90.,74.,70.,156.,215.,90.,80.,100.,170.];for width in &mut widths{*width*=(self.cfg.font/16.).max(1.);}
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
 let mut nav=None;let top=ui.cursor().min;let w=ui.available_width();ui.allocate_space(vec2(w,n as f32*pitch));
 for idx in first..end{let it=&rows[idx];let r=Rect::from_min_size(top+vec2(0.,idx as f32*pitch),vec2(w,h));let res=ui.interact(r,ui.id().with(("row",idx)),Sense::click());
 if res.clicked()||res.secondary_clicked(){let ctrl=ctx.input(|i|i.modifiers.command);if !ctrl&&!res.secondary_clicked(){self.sel.clear();}if !self.sel.insert(it.name.clone())&&ctrl{self.sel.remove(&it.name);}}
 if res.double_clicked()&&it.dir{nav=Some(it.name.clone());}
 res.context_menu(|ui|{for a in ["선택 풀기","이름 바꾸기","파일 경로 복사","파일 삭제"]{if ui.add_enabled(self.enabled(a),Button::new(a)).clicked(){cmd=Some(a.into());ui.close_menu();}}});
 if self.sel.contains(&it.name)||res.hovered(){ui.painter().rect_filled(r,2.,if self.sel.contains(&it.name){ui.visuals().selection.bg_fill}else{panel});}
 let mut x=r.left();for i in 0..11{if !self.cfg.cols[i]{continue}let rect=Rect::from_min_size(pos2(x,r.top()),vec2(widths[i],h));let txt=match i{0=>short(&it.name).into(),1 if !it.dir=>human(it.size),2=>it.packed.map(human).unwrap_or_default(),3=>it.packed.map(|v|ratio(it.size,v)).unwrap_or_default(),4=>if it.dir{"폴더".into()}else{kind(Path::new(&it.name)).to_uppercase()},5=>it.date.clone(),6=>above(&it.name).into(),7=>it.method.clone(),8=>it.attr.clone(),9=>it.crc.clone(),10=>it.note.clone(),_=>String::new()};
 if i==0{let mut u=ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(rect.left_center()+vec2(4.,-12.),vec2(24.,24.))));icon(&mut u,if it.dir{10}else{11},accent);}
 ui.painter().with_clip_rect(rect.intersect(clip)).text(rect.left_center()+vec2(if i==0{33.}else{7.},0.),Align2::LEFT_CENTER,txt,FontId::proportional(self.cfg.font),ink);x+=widths[i];}
 res.on_hover_text(&it.name);
 }
 if let Some(n)=nav{self.folder=n;self.sel.clear();self.query.clear();}
 });});
 if let Some(c)=cmd{if self.dlg.is_empty()&&self.msg.is_empty(){self.command(ctx,&c)}}
 }
 fn base(&self,l:&List)->PathBuf{if self.cfg.dest.is_empty(){parent(&l.path).into()}else{PathBuf::from(&self.cfg.dest)}}
 fn add_inputs(&mut self,ui:&mut Ui){
 ui.horizontal(|ui|{if ui.button("파일 추가…").clicked(){if let Some(v)=FileDialog::new().pick_files(){self.paths.extend(v);self.analysis.clear();}}
 if ui.button("폴더 추가…").clicked(){if let Some(p)=FileDialog::new().pick_folder(){self.paths.push(p);self.analysis.clear();}}
 if ui.button("모두 빼기").clicked(){self.paths.clear();self.analysis.clear();}});
 let mut remove=None;ScrollArea::vertical().max_height(112.).id_salt("inputs").show(ui,|ui|{
 for (i,p)in self.paths.iter().enumerate(){ui.horizontal(|ui|{if ui.small_button("빼기").clicked(){remove=Some(i)}ui.label(format!("{}   ·   {}",classify(p),p.display()));});}
 });if let Some(i)=remove{self.paths.remove(i);self.analysis.clear();}
 }
 fn pack_opts(ui:&mut Ui,s:&mut Settings,adv:bool){
 ui.horizontal_wrapped(|ui|{ui.label("작업 목적");let orig=s.purpose;choose(ui,"purpose",&mut s.purpose,PURPOSE);if orig!=s.purpose{
 s.level=[2,6,1,3,5,1][s.purpose];s.smart=true;s.solid=s.purpose!=2;s.verify=s.purpose!=2;if s.purpose==5{s.ram=96;s.threads=1;}}
 ui.label("형식");choose(ui,"format",&mut s.format,FORMATS);});
 let k=FORMATS[s.format];if k!="tar"{ui.horizontal_wrapped(|ui|{ui.label("압축 수준");if k!="zip"&&s.level==0{s.level=2}if !matches!(k,"zip"|"7z")&&s.level>=5&&s.level<=6{s.level=4;}
 ComboBox::from_id_salt("level").selected_text(LEVELS[s.level]).show_ui(ui,|ui|{for (idx,l) in LEVELS.iter().enumerate(){if idx==0&&k!="zip"||idx>=5&&idx<=6&&!matches!(k,"zip"|"7z"){continue}ui.selectable_value(&mut s.level,idx,*l);}});
 if s.level==7{ui.label("수준");ui.add(DragValue::new(&mut s.custom).range(1..=9));}
 if k=="7z"{ui.checkbox(&mut s.solid,"솔리드 압축");}});}
 if adv||s.level==7{
 if matches!(k,"zip"|"7z"){ui.checkbox(&mut s.smart,"표본 압축으로 효과가 낮은 파일은 저장만 하기");}
 if k=="7z"{ui.horizontal_wrapped(|ui|{if s.level==7{choose(ui,"alg",&mut s.alg,&["LZMA2","LZMA","PPMd"]);}ui.label("사전 MB");ui.add(DragValue::new(&mut s.dict).range(1..=64));ui.label("블록 MB");ui.add(DragValue::new(&mut s.block).range(1..=1024));});}
 ui.horizontal_wrapped(|ui|{if matches!(k,"7z"|"zst"){ui.label("스레드");ui.add(DragValue::new(&mut s.threads).range(1..=16));}ui.label("메모리 목표 MB");ui.add(DragValue::new(&mut s.ram).range(64..=2048));ui.label("분할 MiB (0 끔)");ui.add(DragValue::new(&mut s.split).range(0..=65536));});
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
      let r=ui.add_sized([side-8.,35.],Button::new(RichText::new(PREF[i]).font(if selected{look::bold(13.)}else{FontId::proportional(13.)})).frame(selected).fill(if selected{colors.tint}else{Color32::TRANSPARENT}).stroke(Stroke::NONE));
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
 0=>{ui.horizontal_wrapped(|ui|{ui.checkbox(&mut e.tree,"왼쪽 폴더 트리");ui.checkbox(&mut e.status,"상태 표시줄");ui.checkbox(&mut e.comment,"설명 영역");ui.checkbox(&mut e.right,"이미지 미리보기");});
 ui.label("목록에 표시할 열");ui.horizontal_wrapped(|ui|{for i in 1..11{ui.checkbox(&mut e.cols[i],COLS[i]);}});
 ui.checkbox(&mut e.toolbar,"도구 모음 표시");ui.horizontal_wrapped(|ui|{for i in 0..10{ui.checkbox(&mut e.toolbar_items[i],TOOLS[i]);}});
 ui.horizontal(|ui|{ui.label("한글 글꼴 크기");ui.add(DragValue::new(&mut e.font).range(12. ..=20.));if ui.button(format!("테마  ·  {}  ›",look::NAMES[e.theme])).clicked(){self.page=6;}});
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
       ui.radio_value(&mut e.quick_zip,true,"바로 ZIP으로 압축");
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
 3=>Self::pack_opts(ui,e,true),
 4=>{field(ui,"기본 위치",&mut e.dest);if ui.button("폴더 선택…").clicked(){if let Some(p)=FileDialog::new().pick_folder(){e.dest=p.display().to_string();}}if ui.button("원본 위치 사용").clicked(){e.dest.clear();}
 ui.checkbox(&mut e.auto,"기본값으로 자동 풀기");ui.checkbox(&mut e.open,"완료하면 폴더 열기");ui.label("이름이 같은 경우");choose(ui,"dups",&mut e.collision,&DUPS);ui.label("파일명 해석 · 적용하면 목록을 다시 읽습니다.");choose(ui,"charset",&mut e.encoding,&ENC);}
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
 if self.cfg.encoding!=old.encoding{if let Some(l)=&self.list{let path=l.path.clone();let key=self.key.clone();self.dlg="";self.reset();self.load(ctx,path,key);}}
 }});});
 }
 fn dialogs(&mut self,ctx:&egui::Context){
 if let Some(t)=&mut self.task{
 if !t.hidden{Window::new("작업 진행").id(Id::new("job")).collapsible(false).default_width(520.).anchor(Align2::CENTER_CENTER,Vec2::ZERO).show(ctx,|ui|{
 let mut p=t.j.lock().unwrap();let elapsed=t.start.elapsed().as_secs_f64();let speed=(p.done as f64/elapsed.max(0.001))as u64;
 ui.strong(&p.title);ui.label(&p.detail);ui.label(&p.file);
 ui.label(format!("완료 {} / {}개   ·   {} / {}",p.n,p.count,human(p.done),human(p.total)));
 if p.total>0{ui.add(ProgressBar::new((p.done as f32/p.total as f32).min(1.)).show_percentage());}else{ui.spinner();}
 if p.size>0{ui.add(ProgressBar::new((p.current as f32/p.size as f32).min(1.)).text("현재 파일"));}
 ui.label(format!("경과 {:.1}초   ·   {}/초   ·   남은 시간 {}",elapsed,human(speed),if p.total>p.done&&speed>0{format!("약 {}초",(p.total-p.done)/speed)}else{"계산 중".to_owned()}));
 if p.output>0{ui.label(format!("기록 {}   ·   현재 절감 {}",human(p.output),ratio(p.done,p.output)));}
 ui.horizontal(|ui|{if ui.button(if p.pause{"계속"}else{"일시정지"}).clicked(){p.pause=!p.pause;}if ui.button("취소").clicked(){p.cancel=true;p.pause=false;}if ui.button("백그라운드 실행").clicked(){t.hidden=true;}ui.checkbox(&mut self.after,"완료 후 폴더 열기");});});}return}
 if !self.msg.is_empty(){let mut open=true;Window::new("ONGI ZIP").open(&mut open).collapsible(false).default_width(515.).anchor(Align2::CENTER_CENTER,Vec2::ZERO).show(ctx,|ui|{
 ScrollArea::vertical().max_height(ctx.screen_rect().height()*0.62).show(ui,|ui|{ui.add(Label::new(&self.msg).selectable(true).wrap());});
 ui.separator();ui.horizontal(|ui|{if ui.button("확인").clicked(){self.msg.clear();}if ui.button("내용 복사").clicked(){ctx.copy_text(self.msg.clone())}if let Some(p)=&self.last{if ui.button("결과 폴더 열기").clicked(){open_folder(p)}}});});if !open{self.msg.clear()}return}
 let d=self.dlg;if d.is_empty(){return}let mut shown=true;
 Window::new(d).resizable(false).collapsible(false).open(&mut shown).anchor(Align2::CENTER_CENTER,Vec2::ZERO).default_width((if d=="환경설정"{720.0_f32}else{570.0_f32}).min(ctx.screen_rect().width()-60.)).default_height(ctx.screen_rect().height()-116.).show(ctx,|ui|{
 if d=="환경설정"{self.settings(ui,ctx);return}
 ScrollArea::vertical().max_height(ctx.screen_rect().height()-145.).show(ui,|ui|{
 match d{
 "새 압축"=>{
 self.add_inputs(ui);ui.separator();Self::pack_opts(ui,&mut self.pack,self.advanced);
 ui.horizontal_wrapped(|ui|{ui.checkbox(&mut self.advanced,"고급 설정");ui.checkbox(&mut self.individual,"각각 압축");ui.checkbox(&mut self.after,"완료 후 폴더 열기");});
 let k=FORMATS[self.pack.format];if matches!(k,"zip"|"7z"){ui.horizontal(|ui|{ui.label("AES-256 암호 (선택)");ui.add(TextEdit::singleline(&mut self.pass).password(true));});}
 if !self.analysis.is_empty(){ui.label(&self.analysis);}
 if self.pack.level==6{ui.label("같은 형식의 후보를 검사합니다. 큰 자료는 시간과 용량에 따라 후보 수를 제한합니다.");}
 ui.separator();ui.horizontal(|ui|{
 if ui.add_enabled(!self.paths.is_empty(),Button::new("표본 분석")).clicked(){let v=self.paths.clone();let s=self.pack.clone();self.start(ctx,move|j|Ok(Done::Estimate(estimate(&v,&s,j)?)));}
 if ui.add_enabled(!self.paths.is_empty(),Button::new("저장 위치 선택 및 압축…")).clicked(){
 let v=self.paths.clone();let mut s=self.pack.clone();if s.level!=7{s.alg=0}
 let pw=if matches!(k,"zip"|"7z"){self.pass.clone()}else{String::new()};
 if self.individual{if let Some(dir)=FileDialog::new().pick_folder(){self.dlg="";self.start(ctx,move|j|{let mut report=vec![];for x in v{let p=unique(&dir.join(format!("{}.{k}",leaf(&x))));report.push(create(&[x],&p,&s,&pw,j)?);}Ok(Done::Extracted(dir,report.join("\n")))})}}
 else{let name=if v.len()==1{leaf(&v[0])}else{"새 압축파일".into()};
 if let Some(mut p)=FileDialog::new().set_directory(parent(&v[0])).set_file_name(format!("{name}.{k}")).save_file(){if kind(&p)!=k{p=p.with_file_name(format!("{}.{k}",leaf(&p)))}self.dlg="";self.start(ctx,move|j|{let msg=create(&v,&p,&s,&pw,j)?;Ok(Done::Packed(p,pw,msg))})}}
 }});}
 "압축 풀기"|"선택 풀기"|"일괄 풀기"=>{
 let list=self.list.clone();let v=self.multi.clone();let sel=if d=="선택 풀기"{self.sel.clone()}else{Sel::new()};
 field(ui,"대상 폴더",&mut self.path);ui.horizontal(|ui|{if ui.button("찾아보기…").clicked(){if let Some(p)=FileDialog::new().pick_folder(){self.path=p.display().to_string();}}
 if d!="일괄 풀기"{choose(ui,"mode",&mut self.mode,&["지정 위치에 풀기","자동 풀기","파일명 폴더에 풀기"]);}});
 let mut out=PathBuf::from(&self.path);let mut risk=0;
 if d!="일괄 풀기"{let l=list.as_ref().unwrap();out=destination(l,&out,self.mode);ui.label(format!("최종 위치    {}",out.display()));
 let mut bytes=0;let mut n=0;for it in l.items.iter().filter(|x|wanted(x,&sel)&&!x.dir){n+=1;bytes+=it.size;if matches_ext(&it.name,&self.cfg.warn){risk+=1;}}
 ui.label(format!("대상 {n}개    /    {}    /    실행 주의 {risk}개",human(bytes)));}
 else{ui.label(format!("{}개 묶음 · 각각 이름 폴더에 풀기",v.len()));risk=1;}
 ui.horizontal(|ui|{ui.label("이름 충돌");choose(ui,"collision",&mut self.collision,&DUPS);ui.checkbox(&mut self.after,"완료 후 열기");});
 ui.horizontal(|ui|{ui.label("암호 (필요한 경우)");ui.add(TextEdit::singleline(&mut self.pass).password(true));});
 let caution=risk>0||self.collision==2;
 if caution{ui.checkbox(&mut self.confirm,"실행 위험 또는 덮어쓰기 가능성을 확인했습니다.");}
 if ui.add_enabled(!self.path.is_empty()&&(!caution||self.confirm),Button::new("압축 풀기")).clicked(){
 let mut s=self.cfg.clone();s.collision=self.collision;let pw=self.pass.clone();self.dlg="";
 self.start(ctx,move|j|{let mut results=vec![];if d=="일괄 풀기"{for p in v{checkpoint(j)?;let l=scan(&p,&s,&pw,j)?;let to=unique(&destination(&l,&out,2));results.push(extract(&l,&to,&sel,&s,&pw,j)?);}}else{results.push(extract(&list.unwrap(),&out,&sel,&s,&pw,j)?);}Ok(Done::Extracted(out,results.join("\n")))})}}
 "암호로 열기"=>{ui.label("암호가 필요한 압축파일이면 입력한 후 다시 여세요.");ui.add(TextEdit::singleline(&mut self.pass).password(true));if ui.button("다시 열기").clicked(){if let Some(p)=self.pending.clone(){self.dlg="";self.load(ctx,p,self.pass.clone())}}}
 "최근 파일"=>{for p in self.cfg.recent.clone(){if ui.button(p.display().to_string()).clicked(){self.dlg="";self.load(ctx,p,String::new());}}}
 "압축 형식 변환"=>{ui.label("기존 파일을 유지하고 새 파일에 저장합니다. 암호화된 파일은 변환할 수 없습니다.");let mut format=self.pack.format.min(4);choose(ui,"convert",&mut format,&FORMATS[..5]);self.pack.format=format;
 let l=self.list.clone().unwrap();if ui.add_enabled(self.key.is_empty()&&l.items.iter().all(|x|x.attr!="암호화"),Button::new("새 사본으로 변환…")).clicked(){let k=FORMATS[format];if let Some(out)=FileDialog::new().set_file_name(format!("{}-변환.{k}",stem(&l.path))).save_file(){let mut s=self.cfg.clone();s.exclude.clear();s.split=0;self.dlg="";self.start(ctx,move|j|{ensure!(kind(&out)==k,"저장 형식이 다릅니다");let dir=tempfile::tempdir_in(parent(&out))?;extract(&l,dir.path(),&Sel::new(),&s,"",j)?;let v=fs::read_dir(dir.path())?.map(|f|f.map(|e|e.path())).collect::<std::io::Result<Vec<_>>>()?;let msg=create(&v,&out,&s,"",j)?;Ok(Done::Packed(out,String::new(),msg))})}}}
 _=>{if d=="파일 추가"{self.add_inputs(ui)}else if d=="파일 삭제"{ui.label(format!("선택 항목 {}개를 제외한 새 사본을 만듭니다.",self.sel.len()));}else{field(ui,d,&mut self.path);}
 ui.label("기존 ZIP을 보존하며 새 파일로 저장합니다.");
 if ui.add_enabled(d!="파일 추가"||!self.paths.is_empty(),Button::new("사본 저장…")).clicked(){
 let l=self.list.clone().unwrap();if let Some(out)=FileDialog::new().set_file_name(format!("{}-수정.zip",stem(&l.path))).save_file(){let s=self.cfg.clone();let old=self.sel.first().cloned().unwrap_or_default();let new=self.path.clone();let add=self.paths.clone();let remove=if d=="파일 삭제"{self.sel.clone()}else{Sel::new()};self.dlg="";
 self.start(ctx,move|j|{let note=if d=="압축파일 설명 편집"{&new}else{&l.comment};let r=if d=="이름 바꾸기"{Some((old.as_str(),new.as_str()))}else{None};let msg=rewrite(&l,&out,&remove,r,&add,note,&s,j)?;Ok(Done::Packed(out,String::new(),msg))});}}}
 }
 });ui.separator();if ui.button("취소").clicked(){self.dlg="";self.pass.clear();self.pending=None;self.action.clear();}
 });if !shown{self.dlg="";self.pass.clear();self.pending=None;self.action.clear();}
 }

 pub fn draw(&mut self,ctx:&egui::Context){
 if !self.init{self.init=true;self.cfg=Settings::load();
 let args:Vec<_>=std::env::args_os().skip(1).collect();
 if !args.is_empty()&&args[0]!="--screenshot"{
 let p=PathBuf::from(args.last().unwrap());if p.exists(){match args[0].to_str().unwrap_or_default(){
 "--new"=>{
    let paths:Vec<PathBuf>=args.iter().skip(1).map(PathBuf::from).collect();
    if !self.cfg.quick_zip{self.show_new(paths)}else{
       // 한 번의 선택은 ZIP 한 개로 묶고, 성공했을 때만 작업 창을 닫는다.
       let mut s=self.cfg.clone();s.split=0;
       self.start(ctx,move|j|{
          let first=paths.first().ok_or_else(||anyhow::anyhow!("압축할 파일을 선택하세요."))?;
          ensure!(first.file_name().is_some(),"드라이브 전체를 바로 압축할 수 없습니다.");
          let base=if paths.len()>1{
             let folder=leaf(parent(first));if folder.is_empty(){"새 압축".into()}else{folder}
          }else if first.is_dir(){leaf(first)}else{stem(first)};
          let out=unique(&parent(first).join(format!("{base}.zip")));
          create(&paths,&out,&s,"",j)?;
          Ok(Done::QuickZip)
       });
    }
 }
 "--quick"|"--each"=>{let out=unique(&p.with_file_name(format!("{}.zip",leaf(&p))));let mut s=self.cfg.clone();s.split=0;self.start(ctx,move|j|{let m=create(&[p],&out,&s,"",j)?;Ok(Done::Packed(out,String::new(),m))});}
 key=>{self.action=match key{"--here"=>"여기 풀기","--auto"=>"자동 풀기","--named"=>"이름 폴더에 풀기","--choose"=>"압축 풀기","--test"=>"압축파일 검사",_=>""}.into();self.load(ctx,p,String::new());}
 }}}
 }
 self.poll(ctx);
 look::style(ctx,self.colors(ctx),self.cfg.font);
 let title=format!("ONGI ZIP     {}",self.list.as_ref().map(|l|format!("—   {}",leaf(&l.path))).unwrap_or_default());
 let tag=format!("{title} {}",self.cfg.top);if self.title!=tag{self.title=tag;ctx.send_viewport_cmd(ViewportCommand::Title(title));if !std::env::args_os().any(|a|a=="--screenshot"){ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if self.cfg.top{WindowLevel::AlwaysOnTop}else{WindowLevel::Normal}));}}
 if self.task.is_some()&&ctx.input(|i|i.viewport().close_requested()){ctx.send_viewport_cmd(ViewportCommand::CancelClose);if let Some(t)=&mut self.task{t.j.lock().unwrap().cancel=true;t.hidden=false;}}
 if self.task.is_none()&&self.dlg.is_empty()&&self.msg.is_empty(){
 if !ctx.wants_keyboard_input(){for &(a,key,ctrl,shift,_)in KEYS{if ctx.input(|i|i.key_pressed(key)&&i.modifiers.command==ctrl&&i.modifiers.shift==shift&&!i.modifiers.alt){self.command(ctx,a);break}}}
 let paths:Vec<_>=ctx.input(|i|i.raw.dropped_files.iter().filter_map(|f|f.path.clone()).collect());
 if !paths.is_empty(){if paths.len()==1&&paths[0].is_file()&&OPEN.contains(&kind(&paths[0]).as_str()){self.load(ctx,paths[0].clone(),String::new());}else if self.enabled("파일 추가"){self.command(ctx,"파일 추가");self.paths=paths;}else{self.show_new(paths);}}
 }
 if ctx.input(|i|i.key_pressed(Key::Escape)){if !self.msg.is_empty(){self.msg.clear()}else if self.task.is_none(){if self.dlg.is_empty(){self.query.clear();}self.dlg="";self.pass.clear();self.pending=None;self.action.clear();}}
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
  screen.command(&ctx,"자동 풀기");ensure!(screen.mode==1);screen.dlg="";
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
