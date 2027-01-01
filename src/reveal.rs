//! 푼 결과를 이미 열려 있는 탐색기 창에서 골라 줍니다. 새 창은 띄우지 않습니다.
//! 작은 작업창이 저절로 닫혀도, 우클릭했던 폴더에서 방금 생긴 폴더가 선택되어 있어 바로 찾을 수 있습니다.
use std::{path::{Path,PathBuf},os::windows::ffi::OsStrExt,sync::{Mutex,mpsc::{Receiver,channel}},thread::sleep,time::Duration};
use windows::{core::{Interface,Result,PCWSTR,VARIANT},Win32::{System::Com::*,UI::{Shell::{*,Common::ITEMIDLIST}}}};

/// 한 번에 골라 줄 최대 개수. 많으면 폴더만 봐도 찾을 수 있다.
const MOST:usize=50;
static BUSY:Mutex<Option<Receiver<()>>>=Mutex::new(None);

/// 작업을 붙잡지 않도록 따로 실행한다. 탐색기가 답하지 않아도 프로그램은 finish에서 정한 시간 뒤에 끝난다.
pub fn later(found:Vec<PathBuf>){
 if found.is_empty()||found.len()>MOST{return}
 let (tx,rx)=channel();*BUSY.lock().unwrap()=Some(rx);
 std::thread::spawn(move||{let _=select(&found);let _=tx.send(());});
}
pub fn finish(limit:Duration){if let Some(rx)=BUSY.lock().unwrap().take(){let _=rx.recv_timeout(limit);}}

fn wide(p:&Path)->Vec<u16>{
 // 탐색기 함수는 \\?\ 로 시작하는 경로를 받지 못한다.
 let t=p.as_os_str().to_string_lossy();let t=t.strip_prefix(r"\\?\").filter(|t|!t.starts_with("UNC")).unwrap_or(&t);
 std::ffi::OsStr::new(t).encode_wide().chain(Some(0)).collect()
}
struct Id(*mut ITEMIDLIST);
impl Id{fn new(p:&Path)->Result<Self>{let w=wide(p);let mut id=std::ptr::null_mut();unsafe{SHParseDisplayName(PCWSTR(w.as_ptr()),None,&mut id,0,None)?;}Ok(Self(id))}}
impl Drop for Id{fn drop(&mut self){unsafe{CoTaskMemFree(Some(self.0 as *const _))}}}

fn select(found:&[PathBuf])->Result<()>{unsafe{
 CoInitializeEx(None,COINIT_APARTMENTTHREADED|COINIT_DISABLE_OLE1DDE).ok()?;
 struct Close;impl Drop for Close{fn drop(&mut self){unsafe{CoUninitialize()}}}let _close=Close;
 let Some(folder)=found[0].parent()else{return Ok(())};let home=Id::new(folder)?;
 for p in found{let w=wide(p);SHChangeNotify(if p.is_dir(){SHCNE_MKDIR}else{SHCNE_CREATE},SHCNF_PATHW|SHCNF_FLUSHNOWAIT,Some(w.as_ptr()as *const _),None);}
 let all:IShellWindows=CoCreateInstance(&ShellWindows,None,CLSCTX_ALL)?;
 let mut open:Vec<IDispatch>=(0..all.Count()?).filter_map(|i|all.Item(&VARIANT::from(i)).ok()).collect();
 // 바탕 화면은 창 목록에 없어 따로 찾는다.
 let mut hwnd=0;if let Ok(d)=all.FindWindowSW(&VARIANT::from(0),&VARIANT::default(),SWC_DESKTOP,&mut hwnd,SWFO_NEEDDISPATCH){open.push(d);}
 let ids:Vec<Id>=found.iter().filter_map(|p|Id::new(p).ok()).collect();
 for d in open{let _=pick(&d,&home,&ids);}
 Ok(())
}}
unsafe fn pick(d:&IDispatch,home:&Id,ids:&[Id])->Result<()>{
 let s:IServiceProvider=d.cast()?;let b:IShellBrowser=s.QueryService(&SID_STopLevelBrowser)?;
 let v:IShellView=b.QueryActiveShellView()?;let f:IFolderView=v.cast()?;let p:IPersistFolder2=f.GetFolder()?;
 let here=Id(p.GetCurFolder()?);if !ILIsEqual(here.0,home.0).as_bool(){return Ok(())}
 for (i,id) in ids.iter().enumerate(){let child=ILFindLastID(id.0);
  // 방금 생긴 항목이 목록에 나타날 때까지 잠깐 기다린다.
  for _ in 0..6{if f.GetItemPosition(child).is_ok(){break}sleep(Duration::from_millis(100));}
  let how=if i==0{SVSI_SELECT.0|SVSI_DESELECTOTHERS.0|SVSI_ENSUREVISIBLE.0|SVSI_FOCUSED.0}else{SVSI_SELECT.0};
  v.SelectItem(child,how as u32)?;
 }
 Ok(())
}
