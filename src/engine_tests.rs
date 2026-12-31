//! 큰 파일 동시 압축과 폴더째 옮기기 시험.
use super::*;
/// 글자처럼 줄어드는 부분과 줄지 않는 부분이 섞인 자료.
fn mixed(n:usize)->Vec<u8>{
 let mut x=1u32;(0..n).map(|i|{x^=x<<13;x^=x>>17;x^=x<<5;if (i>>16)%3==0{x as u8}else{b"abcdefgh \r\n01234"[(x>>7)as usize%16]}}).collect()
}
fn put(p:&Path,v:&[u8]){fs::create_dir_all(parent(p)).unwrap();fs::write(p,v).unwrap()}
/// 다른 프로그램처럼 항목 전체를 한 줄기로 푼다.
fn plain(p:&Path,name:&str,pw:&str)->Result<Vec<u8>>{
 let mut a=zip::ZipArchive::new(File::open(p)?)?;let i=a.index_for_name(name).context("없음")?;let mut v=vec![];
 let mut e=if pw.is_empty(){a.by_index(i)?}else{a.by_index_decrypt(i,pw.as_bytes())?};e.read_to_end(&mut v)?;Ok(v)
}
fn no_temp(dir:&Path){for e in fs::read_dir(dir).unwrap(){let n=leaf(&e.unwrap().path());assert!(!n.starts_with(".ongi-"),"임시 파일이 남음: {n}");}}

#[test]
fn big_files_stay_standard(){
 let t=tempfile::tempdir().unwrap();let d=t.path().join("묶음");let m=1<<20;
 let sizes=[m+1,2*m-1,2*m,2*m+1,3*m+12345];
 for n in sizes{put(&d.join(format!("큰 {n}.txt")),&mixed(n));}put(&d.join("작은.txt"),b"small");
 let s=Settings::default();let z=t.path().join("a.zip");create(&[d.clone()],&z,&s,"",&job()).unwrap();
 for n in sizes{assert!(plain(&z,&format!("묶음/큰 {n}.txt"),"").unwrap()==mixed(n),"{n}");}
 let l=scan(&z,&s,"",&job()).unwrap();verify(&l,&s,"",&job()).unwrap();
 // 저사양 PC(한 스레드)에서도 결과가 바이트까지 같다.
 let one=t.path().join("b.zip");create(&[d.clone()],&one,&Settings{purpose:5,..s.clone()},"",&job()).unwrap();assert!(fs::read(&z).unwrap()==fs::read(&one).unwrap());
 let out=t.path().join("out");extract(&l,&out,&Default::default(),&s,"",&job()).unwrap();
 for n in sizes{assert!(fs::read(out.join(format!("묶음/큰 {n}.txt"))).unwrap()==mixed(n));}no_temp(t.path());
}
#[test]
fn damage_in_a_piece_is_found(){
 let t=tempfile::tempdir().unwrap();let f=t.path().join("a.txt");put(&f,&mixed(3<<20));let s=Settings::default();let j=job();
 let z=t.path().join("a.zip");let src=gather(&[f],&j).unwrap();let mut w=zip::ZipWriter::new(File::create(&z).unwrap());let pieces=zip_add(&mut w,&src,&s,"",&j).unwrap();w.finish().unwrap();
 assert_eq!(pieces["a.txt"].len(),3);
 let check=|p:&Path|scan(p,&s,"",&j).and_then(|l|verify_with(&l,&s,"",&j,&pieces));check(&z).unwrap();
 let good=fs::read(&z).unwrap();let ends:u64=pieces["a.txt"].iter().map(|p|p.len as u64).sum();
 for at in [100,1<<20,good.len()/2,35+ends as usize,36+ends as usize]{let mut v=good.clone();v[at]^=0x55;let bad=t.path().join("bad.zip");fs::write(&bad,v).unwrap();assert!(check(&bad).is_err(),"{at}");}
}
#[test]
fn cancel_leaves_nothing(){
 let t=tempfile::tempdir().unwrap();let f=t.path().join("a.txt");put(&f,&mixed(24<<20));let z=t.path().join("a.zip");let j=job();
 std::thread::scope(|s|{let h=s.spawn(||create(&[f.clone()],&z,&Settings::default(),"",&j));
  while !h.is_finished()&&j.lock().unwrap().done<2<<20{std::thread::sleep(Duration::from_millis(1));}j.lock().unwrap().cancel=true;
  assert!(format!("{:#}",h.join().unwrap().unwrap_err()).contains("취소"));});
 assert!(!z.exists());no_temp(t.path());
}
#[test]
fn password_split_and_edit_still_work(){
 let t=tempfile::tempdir().unwrap();let f=t.path().join("a.txt");let data=mixed(5<<20);put(&f,&data);let s=Settings::default();let j=job();
 let z=t.path().join("암호.zip");create(&[f.clone()],&z,&s,"비밀",&j).unwrap();assert!(plain(&z,"a.txt","비밀").unwrap()==data);assert!(plain(&z,"a.txt","틀림").is_err());
 let z=t.path().join("나눔.zip");create(&[f.clone()],&z,&Settings{split:1,..s.clone()},"",&j).unwrap();let back=t.path().join("합침.zip");join_file(&t.path().join("나눔.zip.001"),&back,&j).unwrap();assert!(plain(&back,"a.txt","").unwrap()==data);
 let small=t.path().join("b.txt");put(&small,b"b");let z=t.path().join("b.zip");create(&[small],&z,&s,"",&j).unwrap();let l=scan(&z,&s,"",&j).unwrap();
 let e=t.path().join("편집.zip");rewrite(&l,&e,&Default::default(),None,&[f],"",&s,&j).unwrap();assert!(plain(&e,"a.txt","").unwrap()==data);
}
fn sample(t:&Path)->(PathBuf,List,Settings){
 let d=t.join("원본/묶음");for i in 0..60{put(&d.join(format!("하위{}/깊이/{i}.txt",i%5)),format!("내용 {i}").as_bytes());}put(&d.join("큰.txt"),&mixed(2<<20));fs::create_dir_all(d.join("빈 폴더")).unwrap();
 let s=Settings::default();let z=t.join("a.zip");create(&[d],&z,&s,"",&job()).unwrap();let l=scan(&z,&s,"",&job()).unwrap();(z,l,s)
}
fn complete(d:&Path){for i in 0..60{assert_eq!(fs::read(d.join(format!("하위{}/깊이/{i}.txt",i%5))).unwrap(),format!("내용 {i}").as_bytes());}assert!(fs::read(d.join("큰.txt")).unwrap()==mixed(2<<20));assert!(d.join("빈 폴더").is_dir());}
#[test]
fn new_folder_moves_whole_and_old_folder_merges(){
 let t=tempfile::tempdir().unwrap();let (_,l,s)=sample(t.path());let j=job();
 let out=t.path().join("새/곳");extract(&l,&out,&Default::default(),&s,"",&j).unwrap();complete(&out.join("묶음"));no_temp(t.path());
 // 이미 있는 폴더에는 섞이고, 있던 파일은 설정대로 지킨다.
 let out=t.path().join("있던 곳");let old=out.join("묶음/하위0/깊이/0.txt");put(&out.join("묶음/내 파일.txt"),b"mine");put(&old,b"old");
 let read=|p:&Path|fs::read(p).unwrap();
 extract(&l,&out,&Default::default(),&s,"",&j).unwrap();assert_eq!(read(&old),b"old");assert_eq!(read(&old.with_file_name("0 (2).txt")),"내용 0".as_bytes());
 extract(&l,&out,&Default::default(),&Settings{collision:1,..s.clone()},"",&j).unwrap();assert_eq!(read(&old),b"old");
 extract(&l,&out,&Default::default(),&Settings{collision:2,..s.clone()},"",&j).unwrap();complete(&out.join("묶음"));assert_eq!(read(&old.with_file_name("0.txt.ongi-backup")),b"old");
 assert_eq!(read(&out.join("묶음/내 파일.txt")),b"mine");no_temp(&out);
}
#[test]
fn folder_appearing_midway_is_merged_not_replaced(){
 let t=tempfile::tempdir().unwrap();let (_,l,s)=sample(t.path());let out=t.path().join("받는 곳");fs::create_dir(&out).unwrap();
 std::thread::scope(|x|{let h=x.spawn(||extract(&l,&out,&Default::default(),&s,"",&job()));
  while !h.is_finished()&&!fs::read_dir(&out).unwrap().flatten().any(|e|e.path().join("tree/묶음").exists()){std::thread::yield_now();}
  put(&out.join("묶음/남의 파일.txt"),b"keep");h.join().unwrap().unwrap();});
 complete(&out.join("묶음"));assert_eq!(fs::read(out.join("묶음/남의 파일.txt")).unwrap(),b"keep");no_temp(&out);
}
#[test]
fn busy_folder_falls_back_to_each_file(){
 // 폴더 이동이 끝내 안 되는 상황: 받는 이름을 다른 것이 차지했다.
 let t=tempfile::tempdir().unwrap();let tmp=t.path().join(".ongi-x");let mut x=Trees::new(t.path(),&tmp);
 let p=x.place(&t.path().join("새/a.txt")).unwrap();put(&p,b"a");assert!(x.place(&t.path().join("a.txt")).is_none());
 fs::create_dir(t.path().join("새")).unwrap();x.settle(&mut Dirs::default(),&job()).unwrap();
 assert!(!x.moved(&t.path().join("새/a.txt"))&&p.exists());assert!(move_new(&tmp.join("tree/새"),&t.path().join("새")).is_err()&&p.exists());
}
#[test]
fn damaged_or_cancelled_extract_leaves_no_folder(){
 let t=tempfile::tempdir().unwrap();let (z,l,s)=sample(t.path());let out=t.path().join("곳");fs::create_dir(&out).unwrap();
 let mut v=fs::read(&z).unwrap();let n=v.len();v[n/2]^=0x55;fs::write(&z,v).unwrap();
 assert!(extract(&l,&out,&Default::default(),&s,"",&job()).is_err());assert_eq!(fs::read_dir(&out).unwrap().count(),0);
 let j=job();j.lock().unwrap().cancel=true;assert!(extract(&l,&out,&Default::default(),&s,"",&j).is_err());assert_eq!(fs::read_dir(&out).unwrap().count(),0);
}
