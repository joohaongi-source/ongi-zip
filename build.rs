// 잠금 파일에 고정한 의존성의 SPDX 식별자와 배포 고지만 모읍니다.
use std::{fs,env,path::PathBuf,collections::{BTreeMap,BTreeSet}};
// Windows 탐색기와 우클릭 메뉴가 실행 파일에서 크기별 아이콘을 읽도록 한다.
fn windows_icon(out:&std::path::Path) {
 println!("cargo:rerun-if-changed=src/ongi-zip.ico");
 println!("cargo:rerun-if-env-changed=RC");
 let rc=env::var_os("RC").map(PathBuf::from).or_else(||{
    let kits=PathBuf::from(env::var_os("ProgramFiles(x86)")?).join("Windows Kits/10/bin");
    fs::read_dir(kits).ok()?.flatten().map(|d|d.path().join("x64/rc.exe")).filter(|p|p.is_file()).max()
 }).unwrap_or_else(||"rc.exe".into());
 let script=out.join("ongi.rc");
 let res=out.join("ongi.res");
 fs::write(&script,"1 ICON \"src/ongi-zip.ico\"\r\n").unwrap();
 let status=std::process::Command::new(rc).args(["/nologo","/fo"]).arg(&res).arg(&script)
   .status().expect("Windows SDK의 rc.exe를 찾을 수 없습니다.");
 assert!(status.success(),"온기집 아이콘 리소스 생성 실패");
 println!("cargo:rustc-link-arg={}",res.display());
}
fn main(){
 println!("cargo:rerun-if-changed=Cargo.lock");
 let out=PathBuf::from(env::var_os("OUT_DIR").unwrap());
 if env::var("CARGO_CFG_TARGET_OS").as_deref()==Ok("windows"){windows_icon(&out);}
 let root=env::var_os("CARGO_HOME").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env::var_os("USERPROFILE").unwrap_or_default()).join(".cargo"));
 let folders:Vec<_>=fs::read_dir(root.join("registry/src")).into_iter().flatten().flatten().map(|v|v.path()).collect();
 let lock=fs::read_to_string("Cargo.lock").unwrap();
 let mut licenses=BTreeMap::<String,BTreeSet<String>>::new();
 let mut table=String::from("crate\tversion\tlicense\ttexts\tchecksum\n");
 let get=|s:&str,key:&str|->String{s.lines().find_map(|l|l.strip_prefix(&format!("{key} = \""))).and_then(|l|l.strip_suffix('"')).unwrap_or("").into()};
 for entry in lock.split("[[package]]").skip(1){
 let name=get(entry,"name");if name=="ongi-zip"{continue}
 let version=get(entry,"version");let id=format!("{name}-{version}");let mut spdx=String::from("unverified");let mut count=0;
 if let Some(folder)=folders.iter().map(|r|r.join(&id)).find(|p|p.is_dir()){
 if let Ok(toml)=fs::read_to_string(folder.join("Cargo.toml")){let tag=get(&toml,"license");if !tag.is_empty(){spdx=tag;}}
 let mut dirs=vec![folder.clone()];for sub in ["LICENSES","licenses","license","zstd","zlib","src","bzip2","libz-sys","lib","assets","fonts","vendor/unrar"]{let d=folder.join(sub);if d.is_dir(){dirs.push(d)}}
 for d in dirs{for f in fs::read_dir(d).into_iter().flatten().flatten(){
 let n=f.file_name().to_string_lossy().to_uppercase();
 if !["LICENSE","LICENCE","COPYING","NOTICE","COPYRIGHT","UNLICENSE","OFL","ACKNOW"].iter().any(|k|n.starts_with(k))||!f.path().is_file(){continue}
 if let Ok(t)=fs::read_to_string(f.path()){if t.len()<300000{licenses.entry(t).or_default().insert(id.clone());count+=1;}}
 }}}
 table+=&format!("{name}\t{version}\t{spdx}\t{count}\t{}\n",get(entry,"checksum"));
 }
 let mut text=format!("ONGI ZIP {} — Cargo dependency notices\nIncludes development and platform-specific dependencies. See inventory for unverified entries.\n",env!("CARGO_PKG_VERSION"));
 for (body,ids) in licenses{text+=&format!("\n\n------- {} -------\n{body}",ids.into_iter().collect::<Vec<_>>().join(", "));}
 fs::write(out.join("NOTICE.txt"),text).unwrap();fs::write(out.join("inventory.tsv"),table).unwrap();
}
