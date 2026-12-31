//! 끌어서 풀기. 목록에서 고른 항목을 탐색기나 다른 프로그램에 끌어다 놓으면 풀어서 건넵니다.
//! 끄는 동안에는 앞으로 생길 임시 경로만 알려 주고, 마우스를 놓는 순간에 실제로 풉니다.
use crate::{engine::*,flow};
use anyhow::{Result,anyhow,ensure};
use std::{cell::{Cell,RefCell},collections::BTreeSet,mem::ManuallyDrop,os::windows::ffi::OsStrExt,path::PathBuf,rc::Rc,sync::Arc,time::{Duration,Instant}};
use windows::{core::{implement,GUID,HRESULT,HSTRING},Win32::{
 Foundation::*,
 System::{Com::*,Memory::*,Ole::*,SystemServices::{MK_LBUTTON,MODIFIERKEYS_FLAGS},Threading::GetCurrentProcessId},
 UI::{Shell::*,WindowsAndMessaging::*}}};

type Sel=BTreeSet<String>;
/// 탐색기는 이보다 긴 경로를 받지 못한다.
const LONGEST:usize=258;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum End{Dropped,Refused,Cancelled}

/// 건넬 항목. 폴더를 골랐으면 그 안의 항목은 따로 넣지 않고, 제외할 확장자는 뺀다.
pub fn pick(l:&List,sel:&Sel,s:&Settings)->Vec<String>{
 let files:BTreeSet<&str>=l.items.iter().filter(|x|!x.dir).map(|x|x.name.as_str()).collect();
 sel.iter().filter(|n|!n.match_indices('/').any(|(i,_)|sel.contains(&n[..i]))&&!(files.contains(n.as_str())&&matches_ext(n,&s.exclude))).cloned().collect()
}
/// 한 번 끌어 놓을 묶음. paths는 놓은 뒤에 생길 임시 파일의 위치다.
pub struct Parcel{list:Arc<List>,sel:Sel,cfg:Settings,pw:String,dir:PathBuf,paths:Vec<PathBuf>}
impl Parcel{
 pub fn new(list:Arc<List>,picks:Vec<String>,cfg:Settings,pw:String,dir:PathBuf)->Self{
  let paths=picks.iter().map(|n|dir.join(n.replace('/',"\\"))).collect();
  Self{list,sel:picks.into_iter().collect(),cfg,pw,dir,paths}
 }
 pub fn paths(&self)->&[PathBuf]{&self.paths}
 pub fn too_long(&self)->bool{
  let base=self.dir.as_os_str().encode_wide().count()+1;
  self.list.items.iter().any(|x|wanted(x,&self.sel)&&base+x.name.encode_utf16().count()>LONGEST)
 }
 pub fn fill(&self,j:&Job)->Result<()>{
  flow::room(&self.list,&self.sel,&self.dir)?;
  extract(&self.list,&self.dir,&self.sel,&self.cfg,&self.pw,j)?;
  // 안의 파일이 모두 제외된 폴더도 약속한 대로 건넨다.
  for p in &self.paths{if !p.exists(){std::fs::create_dir_all(p)?;}}
  Ok(())
 }
 /// 받는 쪽이 없었거나 실패했을 때 임시 파일을 지운다.
 pub fn discard(&self){let _=std::fs::remove_dir_all(&self.dir);}
}
/// 암호가 맞는지 작은 항목 하나를 끝까지 읽어 확인한다.
pub fn probe(l:&List,sel:&Sel,s:&Settings,pw:&str,j:&Job)->Result<()>{
 let locked=l.items.iter().any(|x|x.attr=="암호화"&&wanted(x,sel));
 let Some(it)=l.items.iter().filter(|x|!x.dir&&x.size>0&&wanted(x,sel)&&(!locked||x.attr=="암호화")).min_by_key(|x|x.size)else{return Ok(())};
 stage(j,"암호 확인",it.size,1);let done=Cell::new(false);
 let r=visit(l,s,pw,&[it.name.clone()].into(),j,|_,r|{std::io::copy(r,&mut std::io::sink())?;done.set(true);Err(anyhow!("확인 끝"))});
 if done.get(){Ok(())}else{r}
}

fn format()->FORMATETC{FORMATETC{cfFormat:CF_HDROP.0,ptd:std::ptr::null_mut(),dwAspect:DVASPECT_CONTENT.0,lindex:-1,tymed:TYMED_HGLOBAL.0 as u32}}
fn matches(f:*const FORMATETC)->bool{unsafe{f.as_ref()}.is_some_and(|f|f.cfFormat==CF_HDROP.0&&f.dwAspect==DVASPECT_CONTENT.0&&f.tymed&TYMED_HGLOBAL.0 as u32!=0)}
/// 탐색기가 읽는 파일 목록 형식(CF_HDROP)으로 경로를 담는다.
fn pack(paths:&[PathBuf])->windows::core::Result<HGLOBAL>{
 let text:Vec<u16>=paths.iter().flat_map(|p|p.as_os_str().encode_wide().chain(Some(0))).chain(Some(0)).collect();
 let head=std::mem::size_of::<DROPFILES>();
 unsafe{
  let h=GlobalAlloc(GMEM_MOVEABLE|GMEM_ZEROINIT,head+text.len()*2)?;let p=GlobalLock(h)as *mut u8;
  if p.is_null(){let e=windows::core::Error::from_win32();let _=GlobalFree(h);return Err(e)}
  std::ptr::write_unaligned(p as *mut DROPFILES,DROPFILES{pFiles:head as u32,fWide:TRUE,..Default::default()});
  std::ptr::copy_nonoverlapping(text.as_ptr()as *const u8,p.add(head),text.len()*2);let _=GlobalUnlock(h);Ok(h)
 }
}
#[implement(IDataObject)]
struct Goods(Vec<PathBuf>);
impl IDataObject_Impl for Goods_Impl{
 fn GetData(&self,f:*const FORMATETC)->windows::core::Result<STGMEDIUM>{
  if !matches(f){return Err(DV_E_FORMATETC.into())}
  Ok(STGMEDIUM{tymed:TYMED_HGLOBAL.0 as u32,u:STGMEDIUM_0{hGlobal:pack(&self.0)?},pUnkForRelease:ManuallyDrop::new(None)})
 }
 fn GetDataHere(&self,_:*const FORMATETC,_:*mut STGMEDIUM)->windows::core::Result<()>{Err(E_NOTIMPL.into())}
 fn QueryGetData(&self,f:*const FORMATETC)->HRESULT{if matches(f){S_OK}else{DV_E_FORMATETC}}
 fn GetCanonicalFormatEtc(&self,_:*const FORMATETC,out:*mut FORMATETC)->HRESULT{if let Some(o)=unsafe{out.as_mut()}{o.ptd=std::ptr::null_mut();}E_NOTIMPL}
 fn SetData(&self,_:*const FORMATETC,_:*const STGMEDIUM,_:BOOL)->windows::core::Result<()>{Err(E_NOTIMPL.into())}
 fn EnumFormatEtc(&self,way:u32)->windows::core::Result<IEnumFORMATETC>{if way!=DATADIR_GET.0 as u32{return Err(E_NOTIMPL.into())}unsafe{SHCreateStdEnumFmtEtc(&[format()])}}
 fn DAdvise(&self,_:*const FORMATETC,_:u32,_:Option<&IAdviseSink>)->windows::core::Result<u32>{Err(OLE_E_ADVISENOTSUPPORTED.into())}
 fn DUnadvise(&self,_:u32)->windows::core::Result<()>{Err(OLE_E_ADVISENOTSUPPORTED.into())}
 fn EnumDAdvise(&self)->windows::core::Result<IEnumSTATDATA>{Err(OLE_E_ADVISENOTSUPPORTED.into())}
}
/// 마우스가 이 프로그램의 창 위에 있는지. 제자리에 놓은 것은 취소로 본다.
fn over_self()->bool{unsafe{
 let mut p=POINT::default();if GetCursorPos(&mut p).is_err(){return false}
 let mut id=0;GetWindowThreadProcessId(WindowFromPoint(p),Some(&mut id));id==GetCurrentProcessId()
}}
struct Trip{parcel:Arc<Parcel>,takes:Cell<bool>,result:RefCell<Option<Result<()>>>}
#[implement(IDropSource)]
struct Source(Rc<Trip>);
impl IDropSource_Impl for Source_Impl{
 fn QueryContinueDrag(&self,escape:BOOL,keys:MODIFIERKEYS_FLAGS)->HRESULT{
  if escape.as_bool(){return DRAGDROP_S_CANCEL}
  if keys.contains(MK_LBUTTON){return S_OK}
  if !self.0.takes.get()||over_self(){return DRAGDROP_S_CANCEL}
  // 받을 곳이 정해진 지금에야 푼다. 끝나면 받는 프로그램이 임시 파일을 복사해 간다.
  let r=fill(&self.0.parcel);let ok=r.is_ok();*self.0.result.borrow_mut()=Some(r);
  if ok{DRAGDROP_S_DROP}else{DRAGDROP_S_CANCEL}
 }
 fn GiveFeedback(&self,effect:DROPEFFECT)->HRESULT{
  self.0.takes.set(effect!=DROPEFFECT_NONE);
  if over_self(){unsafe{if let Ok(c)=LoadCursorW(None,IDC_NO){SetCursor(c);}}return S_OK}
  DRAGDROP_S_USEDEFAULTCURSORS
 }
}
/// Windows 기본 진행 창 (CLSID_ProgressDialog).
const PROGRESS:GUID=GUID::from_u128(0xf8383852_fcd3_11d1_a6b9_006097df5bd4);
/// 다른 스레드에서 풀면서 오래 걸리면 Windows 진행 창을 띄운다.
fn fill(p:&Arc<Parcel>)->Result<()>{
 let j=job();let(q,k)=(p.clone(),j.clone());let work=std::thread::spawn(move||q.fill(&k));
 let start=Instant::now();let mut bar:Option<IProgressDialog>=None;let mut tried=false;
 while !work.is_finished(){
  std::thread::sleep(Duration::from_millis(20));
  unsafe{
   // 메시지 줄을 들여다보기만 해도 Windows가 '응답 없음'으로 보지 않는다.
   let mut m=MSG::default();let _=PeekMessageW(&mut m,None,0,0,PM_NOREMOVE);
   if !tried&&start.elapsed()>Duration::from_millis(700){tried=true;
    bar=CoCreateInstance(&PROGRESS,None,CLSCTX_INPROC_SERVER).ok();
    if let Some(b)=&bar{let _=b.SetTitle(&HSTRING::from("ONGI ZIP"));let _=b.SetLine(1,&HSTRING::from("끌어다 놓은 파일을 푸는 중입니다."),false,None);let _=b.StartProgressDialog(None,None,PROGDLG_AUTOTIME|PROGDLG_NOMINIMIZE,None);}
   }
   if let Some(b)=&bar{
    let (done,total,file)={let v=j.lock().unwrap();(v.done,v.total,v.file.clone())};
    let _=b.SetProgress64(done.min(total),total.max(1));let _=b.SetLine(2,&HSTRING::from(file),true,None);
    if b.HasUserCancelled().as_bool(){j.lock().unwrap().cancel=true;}
   }
  }
 }
 if let Some(b)=bar{unsafe{let _=b.StopProgressDialog();}}
 work.join().unwrap_or_else(|_|Err(anyhow!("작업 처리 오류 · 원본을 확인하세요")))
}
/// 마우스를 놓거나 취소할 때까지 끌기를 진행한다. 화면 스레드에서 왼쪽 버튼을 누른 채 불러야 한다.
pub fn carry(parcel:&Arc<Parcel>)->Result<End>{
 unsafe{OleInitialize(None)?;}
 struct Close;impl Drop for Close{fn drop(&mut self){unsafe{OleUninitialize()}}}let _close=Close;
 let trip=Rc::new(Trip{parcel:parcel.clone(),takes:Cell::new(false),result:RefCell::new(None)});
 let goods:IDataObject=Goods(parcel.paths.clone()).into();let source:IDropSource=Source(trip.clone()).into();
 let mut effect=DROPEFFECT_NONE;let hr=unsafe{DoDragDrop(&goods,&source,DROPEFFECT_COPY,&mut effect)};
 if let Some(Err(e))=trip.result.borrow_mut().take(){return Err(e)}
 ensure!(hr.is_ok(),"끌어 놓기를 시작하지 못했습니다 ({hr:?})");
 Ok(if hr!=DRAGDROP_S_DROP{End::Cancelled}else if effect==DROPEFFECT_NONE{End::Refused}else{End::Dropped})
}
#[cfg(test)]
pub fn round_trip(paths:&[PathBuf])->Result<Vec<PathBuf>>{unsafe{
 use std::{ffi::OsString,os::windows::ffi::OsStringExt};let d:IDataObject=Goods(paths.to_vec()).into();let f=format();ensure!(d.QueryGetData(&f)==S_OK);
 let mut m=d.GetData(&f)?;let h=HDROP(m.u.hGlobal.0);let n=DragQueryFileW(h,u32::MAX,None);
 let v=(0..n).map(|i|{let mut b=vec![0;DragQueryFileW(h,i,None)as usize+1];let k=DragQueryFileW(h,i,Some(&mut b))as usize;PathBuf::from(OsString::from_wide(&b[..k]))}).collect();
 ReleaseStgMedium(&mut m);Ok(v)
}}
