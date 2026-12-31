//! 설치 마법사는 별도 파일이다. 이 모듈은 탐색기 등록과 해제만 담당한다.
#[cfg(test)]
use std::{env,fs};
#[cfg(test)]
use anyhow::{Result,ensure};
#[cfg(debug_assertions)]
pub const INVENTORY:&str=include_str!(concat!(env!("OUT_DIR"),"/inventory.tsv"));

pub fn setup(){
    #[cfg(feature="installer-qa")]
    if let Ok(path)=std::env::current_exe(){
        std::env::set_var("LOCALAPPDATA",path.parent().unwrap().parent().unwrap().join("프로필"));
    }
    let mut args=std::env::args_os().skip(1);
    let action=args.next();
    if args.next().is_some(){return}
    let (enabled,remove)=match action.as_deref().and_then(|a|a.to_str()).unwrap_or_default(){
        "--ongi-register"=>(true,false),
        "--ongi-no-menu"=>(false,false),
        "--ongi-unregister"=>(false,true),
        _=>return
    };
    let Ok(path)=std::env::current_exe() else {std::process::exit(1)};
    let result=crate::shell::installed_menu(&path,enabled,remove);
    std::process::exit(if result.is_ok(){0}else{1});
}

// 실제 사용자 설정과 탐색기 항목을 건드리지 않는 설치·제거 시험.
#[test]
fn installation_menu_roundtrip()->Result<()> {
 use winreg::{RegKey,enums::HKEY_CURRENT_USER};
 let hk=RegKey::predef(HKEY_CURRENT_USER);
 let key=crate::shell::test_root();
 ensure!(hk.open_subkey(&key).is_err());
 let tmp=tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
 let root=tmp.path().join("한글 폴더").join("ONGI ZIP");
 let exe=tmp.path().join("ONGI ZIP Setup.exe");
 fs::write(&exe,b"installation test")?;
 let previous=env::var_os("LOCALAPPDATA");
 env::set_var("LOCALAPPDATA",tmp.path());
 let check=(||->Result<()>{
    let program=root.join("ONGI ZIP.exe");
    fs::create_dir_all(&root)?;
    fs::copy(&exe,&program)?;
    crate::shell::installed_menu(&program,true,false)?;
    ensure!(program.exists() && crate::engine::Settings::load().shell);
    let reg=hk.open_subkey(&key)?;
    let command=|t:&str,i:usize|reg.open_subkey(format!("{t}\\shell\\ONGIZip{i}\\command"));
    for (t,i,flag) in [("*",4,"--new"),("*",5,"--quick"),("Directory",4,"--new"),("Directory",5,"--quick"),
       ("SystemFileAssociations\\.zip",0,"--here"),("SystemFileAssociations\\.7z",2,"--named")]{
       ensure!(command(t,i)?.get_value::<String,_>("")?==format!("\"{}\" {flag} \"%1\"",program.display()));
    }
    ensure!(command("*",0).is_err() && command("Directory",2).is_err());
    // Windows 11 하위 메뉴(installer/Menu.cpp)는 아래 위치로 체크 상태를 읽는다.
    ensure!((4..=6).all(|i|command("*",i).is_ok()) && [0,1,2,7].iter().all(|&i|command("SystemFileAssociations\\.zip",i).is_ok()));
    ensure!(command("SystemFileAssociations\\.zip",3).is_err());
    ensure!(reg.open_subkey("*\\shell\\ONGIZip5")?.get_value::<String,_>("MultiSelectModel")?=="Player");
    let file=root.join("보관 문서.txt");
    fs::write(&file,b"keep")?;
    crate::shell::installed_menu(&program,false,true)?;
    fs::remove_file(&program)?;
    ensure!(!program.exists() && !crate::engine::Settings::load().shell && fs::read(file)?==b"keep");
    for t in ["*","Directory","SystemFileAssociations\\.zip","SystemFileAssociations\\.7z"]{
       for i in 0..8 {ensure!(command(t,i).is_err());}
    }
    Ok(())
 })();
 if let Some(v)=previous{env::set_var("LOCALAPPDATA",v)}else{env::remove_var("LOCALAPPDATA")}
 if hk.open_subkey(&key).is_ok(){hk.delete_subkey_all(&key)?;}
 check
}
