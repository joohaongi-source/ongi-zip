//! 개발 빌드 전용. 지정된 시험 표본만 읽고 프로젝트 안에 시험 결과를 씁니다.
use crate::engine::*;
use anyhow::{Result,ensure,Context};
use std::{fs,path::{Path,PathBuf},time::Instant,collections::{BTreeMap,BTreeSet},io::Write};
fn manifest(p:&Path)->Result<BTreeMap<PathBuf,String>>{
 let mut m=BTreeMap::new();
 for e in walkdir::WalkDir::new(p).min_depth(1){let e=e?;let name=e.path().strip_prefix(p)?.to_path_buf();let h=if e.file_type().is_dir(){"<DIR>".into()}else{digest(e.path(),&job())?};m.insert(name,h);}
 Ok(m)
}
fn stats()->(u64,u64){
 #[repr(C)]struct Mem{size:u32,fault:u32,peak:usize,rest:[usize;7]}
 #[link(name="kernel32")]extern "system"{fn GetCurrentProcess()->isize;fn GetProcessTimes(h:isize,a:*mut u64,b:*mut u64,k:*mut u64,u:*mut u64)->i32;fn K32GetProcessMemoryInfo(h:isize,info:*mut Mem,size:u32)->i32;}
 let (mut a,mut b,mut k,mut u)=(0,0,0,0);
 let mut m=Mem{size:std::mem::size_of::<Mem>()as u32,fault:0,peak:0,rest:[0;7]};
 unsafe{let h=GetCurrentProcess();GetProcessTimes(h,&mut a,&mut b,&mut k,&mut u);K32GetProcessMemoryInfo(h,&mut m,m.size);}
 ((k+u)/10000,m.peak as u64/1024)
}
pub fn run(){
 let root=PathBuf::from(env!("CARGO_MANIFEST_DIR"));
 if !std::env::current_exe().is_ok_and(|p|p.starts_with(root.join("target"))){return}
 let Ok(mode)=fs::read_to_string(root.join("qa-request.txt"))else{return};
 let which=mode.trim();if !matches!(which,"big1"|"big2"|"big3"|"mix2"|"smoke"|"measure"|"measure2"|"inventory"|"extras"|"large"|"package"|"ui"){return}
 let report=root.join(format!("시험-{which}.txt"));
 let Ok(mut w)=fs::File::create(report)else{return};
 let r=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||test(&root,which,&mut w)));
 match r{Ok(Ok(()))=>{let _=writeln!(w,"PASS");},Ok(Err(e))=>{let _=writeln!(w,"FAILED {e:#}");},_=>{let _=writeln!(w,"PANIC");}}
}
fn test(root:&Path,mode:&str,w:&mut fs::File)->Result<()>{
 if mode=="package"{return package(root,w)}if mode=="inventory"{w.write_all(crate::deploy::INVENTORY.as_bytes())?;return Ok(())}if mode=="ui"{return Ok(())}let tmp=tempfile::tempdir_in(root)?;
 let dir=tmp.path();
 let sample=root.parent().unwrap().join("_trash_pending/Bandizip-REA-20261220-201014/sample");
 let input=manifest(&sample)?;let j=job();let settings=Settings{verify:false,..Default::default()};
 ensure!(input.len()==12,"원본 항목 수 {}",input.len());
 let size:u64=gather(&[sample.clone()],&j)?.iter().map(|x|x.size).sum();ensure!(size==4936576);
 writeln!(w,"입력 {size} bytes · 원본 파일별 SHA-256 및 폴더 목록\n{input:?}")?;
 if mode.starts_with("big"){return big(root,dir,mode,w)}if mode=="extras"||mode=="large"||mode=="mix2"{return extra(dir,&sample,mode,w)}let mut idx=0;
 for (k,lev,custom) in [("zip",3,5),("zip",7,9),("7z",3,5),("7z",7,9),("zip",5,9),("7z",5,9),("zip",6,9),("7z",6,9)]{
 if mode=="smoke"&&lev!=3{continue}
 for trial in 1..=if mode.starts_with("measure"){3}else{1}{
 idx+=1;let s=Settings{level:lev,custom,..settings.clone()};
 let p=dir.join(format!("case{idx}.{k}"));let dest=dir.join(format!("out{idx}"));let (cpu,_)=stats();
 let start=Instant::now();let msg=create(&[sample.clone()],&p,&s,"",&j)?;let pack=start.elapsed().as_millis();let bytes=p.metadata()?.len();
 let l=scan(&p,&s,"",&j)?;verify(&l,&s,"",&j)?;
 let a=Instant::now();extract(&l,&dest,&Default::default(),&s,"",&j)?;let unpack=a.elapsed().as_millis();let (cpu2,peak)=stats();
 ensure!(manifest(&dest.join("sample"))?==input,"SHA 또는 구조 불일치 · {k}");
 let t=Instant::now();let sel=BTreeSet::from(["sample/문서/자료 8.csv".to_owned()]);let one=dir.join(format!("sel{idx}"));extract(&l,&one,&sel,&s,"",&j)?;let ms=t.elapsed().as_millis();let x=manifest(&one.join("sample"))?;ensure!(x.len()==2&&x.get(Path::new("문서/자료 8.csv"))==input.get(Path::new("문서/자료 8.csv")));
 writeln!(w,"ROW {k} {lev} {custom} {trial} {bytes} {pack} {unpack} {ms} {} {peak} OK 난수={:?}",cpu2-cpu,l.items.iter().find(|x|x.name.contains("난수")).map(|x|(&x.method,x.packed)))?;if lev==5||lev==6{writeln!(w,"{}",msg.lines().nth(1).unwrap_or_default())?;}
 }
 }
 if mode=="smoke"{
 for k in ["tar","tar.gz","tar.xz","gz","bz2","xz","zst","zip","7z"]{
 let folder=matches!(k,"tar"|"tar.gz"|"tar.xz"|"zip"|"7z");let src=if folder{sample.clone()}else{sample.join("문서/자료 1.csv")};let pw=if k=="zip"||k=="7z"{"테스트용 암호 093"}else{""};
 let p=dir.join(format!("data.{k}"));let dest=dir.join(format!("dest-{k}"));let s=Settings{verify:true,..Default::default()};
 create(&[src.clone()],&p,&s,pw,&j).with_context(||format!("생성 {k}"))?;let l=scan(&p,&s,pw,&j)?;extract(&l,&dest,&Default::default(),&s,pw,&j)?;
 if folder{ensure!(manifest(&dest.join("sample"))?==input)}else{ensure!(digest(&src,&j)?==digest(&dest.join("data"),&j)?)}
 if !pw.is_empty(){ensure!(scan(&p,&s,"wrong",&j).and_then(|a|verify(&a,&s,"wrong",&j)).is_err());}
 writeln!(w,"{k}: SHA-256 OK")?;
 }
 for bad in ["../evil","a/../a","C:/a","/a","a:b","LPT1","NUL.txt","..\\path","a/CON","a."]{ensure!(clean(bad).is_err(),"경로 오류 {bad}");}
 let cancel=job();cancel.lock().unwrap().cancel=true;let p=dir.join("cancel.zip");ensure!(create(&[sample.clone()],&p,&settings,"",&cancel).is_err()&&!p.exists());writeln!(w,"경로 차단 10 · 사전 취소 OK")?;
 for k in ["trial-zip-1.zip","trial-egg-1.egg","trial-alz-1.alz","zip5-1.zip","zip9-1.zip","7z5-1.7z","7z9-1.7z"]{
 let path=if k.starts_with("trial"){root.parent().unwrap().join("_trash_pending/ALZip-REA-20261220-201552").join(k)}else{parent(&sample).join(k)};let l=scan(&path,&settings,"",&j)?;
 if k.ends_with(".zip"){crate::preview::check_rows(&path,&j)?;writeln!(w,"{k} 목록·검색·상위 폴더·빈 폴더 구별·설정 6종·선택 풀기 연결 OK")?;}
 let to=dir.join(format!("external-{k}"));extract(&l,&to,&Default::default(),&settings,"",&j)?;ensure!(manifest(&to.join("sample"))?==input);let doc=to.with_extension("docs-test");let choose=BTreeSet::from(["sample/문서".into()]);extract(&l,&doc,&choose,&settings,"",&j)?;ensure!(manifest(&doc.join("sample/문서"))?==manifest(&sample.join("문서"))?&&manifest(&doc)?.len()==10);writeln!(w,"외부 생성 {k} 전체 및 문서 8개 SHA-256 복원 OK")?;
 }
 }
 ensure!(manifest(&sample)?==input);Ok(())
}

pub fn ui_mode()->bool{
 static ON:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
 *ON.get_or_init(||{let root=PathBuf::from(env!("CARGO_MANIFEST_DIR"));std::env::current_exe().is_ok_and(|p|p.starts_with(root.join("target")))&&fs::read_to_string(root.join("qa-request.txt")).is_ok_and(|s|s.trim()=="ui")})
}

fn extra(dir:&Path,sample:&Path,mode:&str,w:&mut fs::File)->Result<()>{
 let j=job();let s=Settings{level:3,verify:false,..Default::default()};
 if mode=="extras"{
 let p=dir.join("표본.zip");create(&[sample.into()],&p,&s,"",&j)?;
 let list=scan(&p,&s,"",&j)?;
 let edited=dir.join("편집.zip");let add=dir.join("추가🎵.txt");fs::write(&add,b"test")?;
 rewrite(&list,&edited,&BTreeSet::from(["sample/비어있음.txt".into()]),Some(("sample/문서","sample/새 문서")),&[add],"한글 메모",&s,&j)?;
 let l=scan(&edited,&s,"",&j)?;ensure!(l.comment=="한글 메모"&&l.items.iter().any(|x|x.name=="추가🎵.txt")&&l.items.iter().filter(|x|x.name.starts_with("sample/새 문서/")).count()==8&&!l.items.iter().any(|x|x.name=="sample/비어있음.txt"));writeln!(w,"ZIP 사본 추가·삭제·이름 변경·설명 OK")?;
 split_file(&p,1,&j)?;let q=dir.join("합침.zip");join_file(&dir.join("표본.zip.001"),&q,&j)?;ensure!(digest(&q,&j)?==digest(&p,&j)?);writeln!(w,"1MiB 조각 합침 SHA OK")?;
 let out=dir.join("충돌");fs::create_dir_all(out.join("sample"))?;let old=out.join("sample/난수.bin");fs::write(&old,b"keep")?;
 for policy in [1,0,2]{let mut opt=s.clone();opt.collision=policy;extract(&list,&out,&BTreeSet::from(["sample/난수.bin".into()]),&opt,"",&j)?;
 if policy==2{ensure!(fs::read(out.join("sample/난수.bin.ongi-backup"))?==b"keep")}else{ensure!(fs::read(&old)?==b"keep")}}
 ensure!(out.join("sample/난수 (2).bin").is_file());writeln!(w,"충돌 3종 및 보존 사본 OK")?;
 let mut bad=fs::read(&p)?;bad.truncate(bad.len()/2);let broken=dir.join("손상.zip");fs::write(&broken,bad)?;ensure!(scan(&broken,&s,"",&j).is_err());writeln!(w,"손상 표본 거부 OK")?;
 let mut opt=s.clone();opt.limit=0;ensure!(extract(&list,&out,&Default::default(),&opt,"",&j).is_err());
 let mut x=Settings::default();x.encoding=1;x.tree=false;x.verify_mb=300;x.format=1;let config=dir.join("prefs.json");x.collision=1;x.dest="D:\\작업 폴더".into();x.warn="exe bat".into();x.status=false;x.save_at(&config)?;
 let mut draft=Settings::load_at(&config);draft.tree=true;drop(draft);
 let y=Settings::load_at(&config);ensure!(y.dest==x.dest && y.warn==x.warn && !y.status && y.collision==1);ensure!(y.encoding==1&&y.verify_mb==300&&!y.tree&&y.format==1);writeln!(w,"해제 상한 및 격리 설정 파일 저장·변경 폐기·다시 읽기 OK")?;
 let tin=dir.join("tiny.bin");fs::write(&tin,&fs::read(sample.join("난수.bin"))?[..223])?;
 let orig=dir.join("forced.zip");create(&[tin.clone()],&orig,&Settings{smart:false,..s.clone()},"",&j)?;
 let optimized=store_expanded(&orig,&j)?.context("저장 방식 재선택 실패")?;
 let mini=scan(optimized.path(),&s,"",&j)?;ensure!(mini.items[0].packed==Some(223));let un=dir.join("tiny-out");extract(&mini,&un,&Default::default(),&s,"",&j)?;ensure!(digest(&tin,&j)?==digest(&un.join("tiny.bin"),&j)?);
 writeln!(w,"실제 압축 결과가 커진 난수 223바이트 저장 전환 및 SHA-256 OK")?;
 let report=estimate(&[sample.into()],&s,&j)?;writeln!(w,"{report}")?;
 }
 if mode=="large"{ensure!(free_bytes(dir)?>18u64<<30,"대용량 시험 여유 공간 부족")}
 let sets=if mode=="large"||mode=="mix2"{vec!["mixed"]}else{vec!["text100","small","unicode","source","image","audio","repeated"]};
 for id in sets{let workspace=tempfile::tempdir_in(dir)?;let base=workspace.path();let src=base.join(id);fs::create_dir(&src)?;
 match id{
 "small"=>for n in 0..2048{fs::write(src.join(format!("문서{n}.txt")),format!("압축 시험 {n}\n").repeat(100))?},
 "unicode"=>for n in ["한국어 공백","東京の空","café","안녕🚲","日本語と中文","קובץ","Україна"]{fs::write(src.join(format!("{n}.txt")),n)?;fs::create_dir(src.join(n))?;},
 "source"=>for n in ["main","engine","preview","legacy","shell"]{let f=format!("{n}.rs");fs::copy(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join(&f),src.join(f))?;},
 "image"=>{let im=image::RgbImage::from_fn(1200,800,|x,y|image::Rgb([(x%255)as u8,(y%255)as u8,((x*y)%255)as u8]));im.save(src.join("테스트.png"))?;im.save(src.join("생성사진.jpg"))?;},
 "audio"=>{let mut a=Vec::new();let n=44100*10u32;a.extend(b"RIFF");a.extend((36+2*n).to_le_bytes());a.extend(b"WAVEfmt ");for v in [16u32,65537,44100,88200,1048578]{a.extend(v.to_le_bytes())}a.extend(b"data");a.extend((2*n).to_le_bytes());for k in 0..n{a.extend(((k as f32*0.06269).sin().mul_add(20000.,0.)as i16).to_le_bytes())}fs::write(src.join("시험음.wav"),a)?;}
 _=>{let n=match id{"big"=>5121,"mixed"=>1024,"text100"=>100,_=>12};let mut f=fs::File::create(src.join("표본.txt"))?;let mut buf=b"2026-12-20,unit,archive-test,00011234567890123\r\n".repeat(30000);buf.truncate(1<<20);
 let random=fs::read(sample.join("난수.bin"))?;for i in 0..n{if i%8==0&&id=="mixed"{f.write_all(&random)?}else{f.write_all(&buf)?}}}
 }
 let original=manifest(&src)?;let bytes:u64=gather(&[src.clone()],&j)?.iter().map(|x|x.size).sum();
 for trial in 1..=3{let t=tempfile::tempdir_in(base)?;let p=t.path().join("result.zip");let (cpu,_)=stats();let start=Instant::now();create(&[src.clone()],&p,&s,"",&j)?;let pack=start.elapsed().as_millis();let l=scan(&p,&s,"",&j)?;let out=t.path().join("out");
 let a=Instant::now();extract(&l,&out,&Default::default(),&s,"",&j)?;let unpack=a.elapsed().as_millis();let (cpu2,peak)=stats();ensure!(manifest(&out.join(id))?==original);writeln!(w,"EXTRA {id} {trial} {bytes} {} {pack} {unpack} {} {peak} OK",l.packed,cpu2-cpu)?;w.flush()?;}
 ensure!(manifest(&src)?==original);
 }
 Ok(())
}

fn big(root:&Path,dir:&Path,mode:&str,w:&mut fs::File)->Result<()>{
 let archive=root.join("_trash_pending/중단된-대용량시험");
 let src=archive.join(".tmpUTThb4/big");ensure!(free_bytes(dir)?>8<<30);
 let orig=manifest(&src)?;let cfg=Settings{verify:false,..Default::default()};let j=job();
 let p=dir.join("test.zip");let dst=dir.join("result");let (c,_)=stats();let start=Instant::now();create(&[src.clone()],&p,&cfg,"",&j)?;let pack=start.elapsed().as_millis();let l=scan(&p,&cfg,"",&j)?;
 writeln!(w,"생성 {} bytes {pack} ms",l.packed)?;let start=Instant::now();extract(&l,&dst,&Default::default(),&cfg,"",&j)?;let unpack=start.elapsed().as_millis();
 let (d,peak)=stats();ensure!(l.total==5369757696&&manifest(&dst.join("big"))?==orig);
 writeln!(w,"EXTRA big {} {} {} {pack} {unpack} {} {peak} OK {orig:?}",mode.chars().last().unwrap(),l.total,l.packed,d-c)?;Ok(())
}

// 설치본을 실행 파일 복사로 만들지 않는다. 마법사와 소스 묶음은 별도 제작 후 검증한다.
fn package(root:&Path,w:&mut fs::File)->Result<()>{
 let version=env!("CARGO_PKG_VERSION");
 let dir=root.join("target/release-package");
 let exe=dir.join("ONGI-ZIP-Work.exe");
 let setup=dir.join(format!("ONGI ZIP Setup {version}.exe"));
 let source=dir.join("ONGI-ZIP-Work-Source.zip");
 let j=job();
 ensure!(digest(&exe,&j)?!=digest(&setup,&j)?,"실행 파일과 설치 파일이 동일합니다");
 for p in [&exe,&setup] {
   let info=fs::read(p)?;
   let pe=u32::from_le_bytes(info[60..64].try_into()?) as usize;
   ensure!(&info[..2]==b"MZ"&&&info[pe..pe+4]==b"PE\0\0");
 }
 let check=tempfile::tempdir_in(root.join("target"))?;
 let l=scan(&source,&Settings::default(),"",&j)?;
 extract(&l,check.path(),&Default::default(),&Settings::default(),"",&j)?;
 for d in ["src","installer"]{ensure!(manifest(&root.join(d))?==manifest(&check.path().join(d))?);}
 for name in ["Cargo.toml","Cargo.lock","build.rs","사용 설명서.md","라이선스.md"]{ensure!(digest(&root.join(name),&j)?==digest(&check.path().join(name),&j)?);}
 for p in [&exe,&setup,&source]{writeln!(w,"{} {}",leaf(p),digest(p,&j)?)?;}
 Ok(())
}
