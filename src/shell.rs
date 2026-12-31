//! 사용자 확인 후에만 HKCU의 ONGI ZIP 전용 항목을 변경합니다.
use winreg::{RegKey,enums::*};
use crate::engine::{Settings,OPEN};
use anyhow::{Result,ensure};
use std::path::Path;
use windows_sys::Win32::UI::Shell::{SHChangeNotify,SHCNE_ASSOCCHANGED,SHCNF_IDLIST};
pub const NAMES:[&str;8]=["여기 풀기","자동 풀기","이름 폴더에 풀기","지정 폴더에 풀기","ONGI ZIP으로 압축하기","ZIP으로 바로 압축","각각 압축","압축파일 검사"];
const FLAGS:[&str;8]=["--here","--auto","--named","--choose","--new","--quick","--each","--test"];
fn clear(root:&RegKey,key:&str)->Result<()>{
 match root.delete_subkey_all(key){Ok(())=>Ok(()),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(()),Err(e)=>Err(e.into())}
}
pub fn apply(old:&Settings,new:&Settings)->Result<()>{
 update(&std::env::current_exe()?,old,new)
}
// 설치 파일이 아닌 실제 실행 파일을 등록한다. 제거할 때도 같은 경로만 정리한다.
fn update(path:&Path,old:&Settings,new:&Settings)->Result<()>{
 let shell=old.shell!=new.shell||old.context!=new.context&&new.shell;
 let ext=old.ext!=new.ext;if !shell&&!ext{return Ok(())}
 let exe=path.to_str().ok_or_else(||anyhow::anyhow!("프로그램 위치 오류"))?;
 let hk=RegKey::predef(HKEY_CURRENT_USER);
 #[cfg(not(any(test,feature="installer-qa")))]
 let (root,_)=hk.create_subkey("Software\\Classes")?;
 #[cfg(feature="installer-qa")]
 #[cfg(not(test))]
 let (root,_)=hk.create_subkey(r"Software\ONGIZipSetupQA021\Classes")?;
 #[cfg(test)]
 let (root,_)=hk.create_subkey(test_root())?;
 if ext{
 ensure!(new.ext.iter().all(|x|OPEN.contains(&x.as_str())),"등록할 수 없는 확장자");
 let progid=r"ONGIZip.Archive";
 let command=format!("\"{exe}\" \"%1\"");
 let ours=root.open_subkey(r"ONGIZip.Archive\shell\open\command").and_then(|v|v.get_value::<String,_>("")).is_ok_and(|s|s.eq_ignore_ascii_case(&command));
 if !new.ext.is_empty(){
   let (app,_)=root.create_subkey(progid)?;
   app.create_subkey(r"shell\open\command")?.0.set_value("",&command)?;
   app.create_subkey("DefaultIcon")?.0.set_value("",&format!("\"{exe}\",0"))?;
 }else if ours{clear(&root,progid)?;}
 if ours || !new.ext.is_empty(){
 for k in OPEN{let key=format!(".{k}\\OpenWithProgids");
 if new.ext.iter().any(|x|x==k){root.create_subkey(&key)?.0.set_value("ONGIZip.Archive",&"")?;}
 else if let Ok(a)=root.open_subkey_with_flags(&key,KEY_SET_VALUE){let _=a.delete_value("ONGIZip.Archive");}}
 }}
 if shell{
 for i in 0..8{let types=if (4..=6).contains(&i){vec!["*".into(),"Directory".into()]}else{OPEN.iter().filter(|x|**x!="001").map(|x|format!("SystemFileAssociations\\.{x}")).collect()};
 for t in types{
 let key=format!("{t}\\shell\\ONGIZip{i}");
 let command=format!("\"{exe}\" {} \"%1\"",FLAGS[i]);
 if !new.shell||!new.context[i]{
    if let Ok(v)=root.open_subkey(format!("{key}\\command")){
       if v.get_value::<String,_>("")?.eq_ignore_ascii_case(&command){clear(&root,&key)?;}
    }
    continue
 }
 let (v,_)=root.create_subkey(key)?;
 v.create_subkey("command")?.0.set_value("",&command)?;
 let label=if FLAGS[i]=="--new"{NAMES[i].to_owned()}else{format!("ONGI ZIP · {}",NAMES[i])};
 v.set_value("",&label)?;
 v.set_value("Icon",&format!("\"{exe}\",0"))?;
 // 16개 이상 골라도 압축과 바로 풀기 항목이 사라지지 않게 한다.
 if !matches!(FLAGS[i],"--choose"|"--test"){v.set_value("MultiSelectModel",&"Player")?;}
 }
 }}
 // 파일 연결 변경 알림에는 경로 인수를 전달하지 않는다.
 if !cfg!(any(test,feature="installer-qa")){unsafe{SHChangeNotify(SHCNE_ASSOCCHANGED as i32,SHCNF_IDLIST,std::ptr::null(),std::ptr::null())}}
 Ok(())
}

#[cfg(test)]
pub fn test_root()->String{format!("Software\\ONGIZipMenuTest-{}",std::process::id())}

pub fn installed_menu(path:&Path,enabled:bool,removing:bool)->Result<()>{
 let file=crate::engine::settings_file();
 let mut cfg:Settings=if file.try_exists()?{
    serde_json::from_slice(&std::fs::read(&file)?)?
 }else{Settings::default()};
 let original=cfg.clone();
 // 기존 사용자 선택을 보존하고 처음 설치할 때는 지정 폴더에 풀기를 뺀 모든 항목을 표시한다.
 if enabled && (!file.exists()||!cfg.context.contains(&true)){
    cfg.context=[true,true,true,false,true,true,true,true];
 }
 let mut before=cfg.clone();
 before.shell=!enabled;
 // 처리 대상인 온기집이 등록한 연결 후보만 제거한다.
 if removing{cfg.ext.clear();}else{before.ext.clear();}
 cfg.shell=enabled;
 if let Err(e)=update(path,&before,&cfg).and_then(|_|cfg.save()){
    update(path,&cfg,&original)?;
    return Err(e)
 }
 Ok(())
}
