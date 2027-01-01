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
fn busy_file_only_slows_its_own_folder(){
 use std::os::windows::fs::OpenOptionsExt;
 let t=tempfile::tempdir().unwrap();let root=t.path().canonicalize().unwrap();let (a,z)=(root.join("a"),root.join("z"));fs::create_dir(&z).unwrap();
 let mut b=Branch::default();for (i,n) in ["새/잠김/1.txt","새/편함/2.txt","새/편함/깊이/3.txt","4.txt"].iter().enumerate(){let p:PathBuf=Path::new(n).components().collect();put(&a.join(&p),n.as_bytes());b.add(&p,Some(i));}
 assert_eq!(b.count,4);
 // 백신처럼 파일을 잡고 있으면 그 폴더만 파일마다 옮길 대상으로 남는다.
 let held=fs::OpenOptions::new().read(true).share_mode(1).open(a.join("새/잠김/1.txt".replace('/',"\\"))).unwrap();
 let (mut left,mut n)=(vec![],0);let r=b.settle(&a,&z,&mut Dirs::default(),&mut 60,&mut left,&mut |k|n+=k,&job());drop(held);r.unwrap();
 left.sort();assert!(left.contains(&3)&&left.len()+n==4,"{left:?} {n}");
 // 이미 있는 이름은 절대 덮어쓰지 않는다.
 put(&z.join("4.txt"),b"mine");assert_eq!(move_new(&a.join("4.txt"),&z.join("4.txt")).unwrap_err().kind(),io::ErrorKind::AlreadyExists);assert_eq!(fs::read(z.join("4.txt")).unwrap(),b"mine");
}
#[test]
fn finishing_step_reports_every_file(){
 let t=tempfile::tempdir().unwrap();let (_,l,s)=sample(t.path());
 for have in [false,true]{let out=t.path().join(format!("곳{have}"));if have{put(&out.join("묶음/하위1/내 것.txt"),b"m");}
  let j=job();extract(&l,&out,&Default::default(),&s,"",&j).unwrap();complete(&out.join("묶음"));
  let p=j.lock().unwrap();assert_eq!((p.title.as_str(),p.n,p.count),("마무리하는 중",61,61));}
}
#[test]
fn damaged_or_cancelled_extract_leaves_no_folder(){
 let t=tempfile::tempdir().unwrap();let (z,l,s)=sample(t.path());let out=t.path().join("곳");fs::create_dir(&out).unwrap();
 let mut v=fs::read(&z).unwrap();let n=v.len();v[n/2]^=0x55;fs::write(&z,v).unwrap();
 assert!(extract(&l,&out,&Default::default(),&s,"",&job()).is_err());assert_eq!(fs::read_dir(&out).unwrap().count(),0);
 let j=job();j.lock().unwrap().cancel=true;assert!(extract(&l,&out,&Default::default(),&s,"",&j).is_err());assert_eq!(fs::read_dir(&out).unwrap().count(),0);
}
/// 60개를 덮어쓰다 하나가 막히면, 이미 바꾼 파일까지 모두 예전 내용으로 돌아온다.
#[test]
fn failed_overwrite_restores_every_old_file(){
 use std::os::windows::fs::OpenOptionsExt;
 let t=tempfile::tempdir().unwrap();let (_,l,s)=sample(t.path());let s=Settings{collision:2,..s};let out=t.path().join("곳");let at=|i:usize|out.join(format!("묶음/하위{}/깊이/{i}.txt",i%5));
 for i in 0..60{put(&at(i),format!("예전 {i}").as_bytes());}
 let held=fs::OpenOptions::new().read(true).share_mode(1).open(at(37)).unwrap();
 let r=extract(&l,&out,&Default::default(),&s,"",&job());drop(held);assert!(r.is_err());
 for i in 0..60{assert_eq!(fs::read(at(i)).unwrap(),format!("예전 {i}").as_bytes(),"{i}");}
 // 막힌 것이 풀리면 모두 바뀌고, 예전 파일은 하나씩 백업된다.
 extract(&l,&out,&Default::default(),&s,"",&job()).unwrap();complete(&out.join("묶음"));
 for i in 0..60{let b=at(i).with_file_name(format!("{i}.txt.ongi-backup"));assert_eq!(fs::read(b).unwrap(),format!("예전 {i}").as_bytes());}no_temp(&out);
}
/// 큰 항목 하나를 조각으로 풀어 보고, 끝까지 조각으로 풀렸는지 알려 준다.
fn joined(p:&Path,j:&Job)->bool{
 let file=Shared::new(File::open(p).unwrap()).unwrap();let mut a=zip::ZipArchive::new(file.clone()).unwrap();let e=a.by_index(0).unwrap();
 let job=Joined{file:&file,start:e.data_start().unwrap(),packed:e.compressed_size(),size:e.size(),crc:e.crc32(),threads:4,j};
 job.fits().unwrap()&&std::thread::scope(|s|{let (tx,rx)=std::sync::mpsc::sync_channel(4);s.spawn(move||while rx.recv().is_ok(){});job.pieces(&tx)}).is_ok_and(|x|x)
}
/// 조각 안에 경계 표시와 똑같은 바이트가 그대로 들어 있는 20MB 남짓한 자료.
fn tricky()->Vec<u8>{let mut v=mixed((20<<20)+777);for i in (5000..v.len()-4).step_by(700_001){v[i..i+4].copy_from_slice(&[0,0,255,255]);}v}
#[test]
fn huge_file_unpacks_in_pieces(){
 let t=tempfile::tempdir().unwrap();let (f,z,out)=(t.path().join("a.txt"),t.path().join("a.zip"),t.path().join("out"));let v=tricky();put(&f,&v);let s=Settings::default();
 create(&[f],&z,&s,"",&job()).unwrap();assert!(joined(&z,&job()));
 let j=job();let l=scan(&z,&s,"",&j).unwrap();extract(&l,&out,&Default::default(),&s,"",&j).unwrap();assert!(fs::read(out.join("a.txt")).unwrap()==v);verify(&l,&s,"",&job()).unwrap();
 // 중간이 깨진 파일과 취소는 아무것도 남기지 않는다.
 let mut bad=fs::read(&z).unwrap();let n=bad.len()/2;bad[n]^=0x55;put(&z,&bad);let out=t.path().join("bad");let l=scan(&z,&s,"",&job()).unwrap();
 assert!(extract(&l,&out,&Default::default(),&s,"",&job()).is_err()&&!out.exists());assert!(verify(&l,&s,"",&job()).is_err());
 let j=job();j.lock().unwrap().cancel=true;assert!(extract(&l,&out,&Default::default(),&s,"",&j).is_err()&&!out.exists());no_temp(t.path());
}
#[test]
fn other_programs_huge_files_still_unpack(){
 let t=tempfile::tempdir().unwrap();let v=tricky();let s=Settings::default();let o=zip::write::SimpleFileOptions::default();
 // 한 줄기 Deflate, 그리고 1MiB마다 경계가 있지만 앞 내용을 참조해서 조각으로는 풀 수 없는 Deflate.
 for linked in [false,true]{
  let z=t.path().join(format!("{linked}.zip"));let mut w=zip::ZipWriter::new(File::create(&z).unwrap());w.start_file("a.txt",o).unwrap();
  if linked{let mut c=flate2::Compress::new(flate2::Compression::new(6),false);
   for x in v.chunks(1<<20){let mut out=Vec::with_capacity(2<<20);c.compress_vec(x,&mut out,flate2::FlushCompress::Sync).unwrap();unsafe{w.get_mut()}.unwrap().write_all(&out).unwrap();}
   let mut h=crc32fast::Hasher::new();h.update(&v);unsafe{w.set_file_metadata(v.len()as u64,h.finalize())}.unwrap();
  }else{w.write_all(&v).unwrap();}w.finish().unwrap();
  assert!(!joined(&z,&job()));let out=t.path().join(format!("out {linked}"));let j=job();let l=scan(&z,&s,"",&j).unwrap();
  extract(&l,&out,&Default::default(),&s,"",&j).unwrap();assert!(fs::read(out.join("a.txt")).unwrap()==v);
 }
}
#[test]
fn mixed_sizes_keep_order_and_stored_damage_is_found(){
 let t=tempfile::tempdir().unwrap();let d=t.path().join("묶음");let j=job();let s=Settings::default();let mut x=88172645463325252u64;
 let random:Vec<u8>=(0..(5<<17)+1).flat_map(|_|{x^=x<<13;x^=x>>7;x^=x<<17;x.to_le_bytes()}).collect();
 for i in 0..6{put(&d.join(format!("{i} 작은.txt")),format!("내용 {i}").as_bytes());put(&d.join(format!("{i} 글.txt")),&mixed((2<<20)+i));put(&d.join(format!("{i} 사진.jpg")),&random[i..]);}put(&d.join("빈 파일"),b"");
 let src=gather(&[d.clone()],&j).unwrap();let z=t.path().join("a.zip");let mut w=zip::ZipWriter::new(File::create(&z).unwrap());let pieces=zip_add(&mut w,&src,&s,"",&j).unwrap();w.finish().unwrap();
 assert_eq!(pieces.len(),12);let l=scan(&z,&s,"",&j).unwrap();verify_with(&l,&s,"",&job(),&pieces).unwrap();
 let out=t.path().join("out");extract(&l,&out,&Default::default(),&s,"",&job()).unwrap();
 let mut a=zip::ZipArchive::new(File::open(&z).unwrap()).unwrap();assert_eq!(a.len(),src.len());let mut at=0;
 for (i,x) in src.iter().enumerate(){let e=a.by_index(i).unwrap();assert_eq!(e.name().unwrap().trim_end_matches('/'),x.name.trim_end_matches('/'));if x.name.ends_with("3 사진.jpg"){assert_eq!(e.compression(),zip::CompressionMethod::Stored);at=e.data_start().unwrap()as usize+(3<<20);}
  if !x.dir{assert!(fs::read(&x.path).unwrap()==fs::read(out.join(&x.name)).unwrap(),"{}",x.name);}}
 let mut bad=fs::read(&z).unwrap();bad[at]^=1;let b=t.path().join("b.zip");put(&b,&bad);let l=scan(&b,&s,"",&j).unwrap();assert!(verify_with(&l,&s,"",&job(),&pieces).is_err());
 let out=t.path().join("bad");assert!(extract(&l,&out,&Default::default(),&s,"",&job()).is_err()&&!out.exists());no_temp(t.path());
}

#[test]
fn ahead_reads_the_same_bytes_with_fewer_requests(){
 let t=tempfile::tempdir().unwrap();let p=t.path().join("a");let v=mixed(700_001);put(&p,&v);let mut a=Ahead::open(&p).unwrap();let mut x=7u32;let mut b=vec![0;200_000];
 for _ in 0..3000{x^=x<<13;x^=x>>17;x^=x<<5;let at=x as usize%(v.len()+50);let n=[1,30,46,4096,8192,65536,150_000][(x>>20)as usize%7];
  a.seek(io::SeekFrom::Start(at as u64)).unwrap();let mut got=0;while got<n{let k=a.read(&mut b[got..n]).unwrap();if k==0{break}got+=k;}
  let want=&v[at.min(v.len())..(at+n).min(v.len())];assert!(&b[..got]==want,"{at} {n}");assert_eq!(a.stream_position().unwrap(),(at+got)as u64);}
 // 압축파일의 항목 머리처럼 8KB마다 30바이트씩 읽기
 let mut a=Ahead::open(&p).unwrap();for i in 0..80{a.seek(io::SeekFrom::Start(i*8192)).unwrap();a.read_exact(&mut b[..30]).unwrap();assert!(b[..30]==v[i as usize*8192..][..30]);}
 assert!(a.asked<=12,"{}",a.asked);
}
#[test]
fn outdated_sizes_are_read_again(){
 let t=tempfile::tempdir().unwrap();let f=t.path().join("글.txt");put(&f,&mixed(3000));let j=job();let s=Settings::default();let mut times=0;
 // 목록의 크기가 틀리면 모든 형식에서 정확한 크기로 한 번 다시 한다.
 for ext in ["zip","7z","tar.gz","gz"]{for wrong in [0,100,5000,2<<20,20<<20]{let z=t.path().join(format!("a{times}.{ext}"));times+=1;let mut n=0;
  gathered(&[f.clone()],&j,|mut src|{n+=1;if n==1{src[0].size=wrong;}create_from(&[f.clone()],src,&z,&s,"",&j)}).unwrap();assert_eq!(n,2,"{ext} {wrong}");
  let l=scan(&z,&s,"",&j).unwrap();assert_eq!(l.total,3000);verify(&l,&s,"",&j).unwrap();}}
 // 계속 바뀌는 파일은 끝없이 반복하지 않고 알린다.
 let z=t.path().join("b.zip");let mut n=0;let e=gathered(&[f.clone()],&j,|mut src|{n+=1;src[0].size=9;create_from(&[f.clone()],src,&z,&s,"",&j)}).unwrap_err();assert_eq!((n,format!("{e}")),(2,"압축 도중 파일 크기 변경".into()));
 assert!(!z.exists());no_temp(t.path());
}
#[test]
fn files_grown_through_a_hard_link_are_packed_whole(){
 // 하드 링크로 커진 파일은 폴더 목록에 예전 크기로 남을 수 있다.
 let t=tempfile::tempdir().unwrap();let d=t.path().join("d");put(&d.join("a.txt"),b"old");let other=t.path().join("other.txt");fs::hard_link(d.join("a.txt"),&other).unwrap();
 fs::OpenOptions::new().append(true).open(&other).unwrap().write_all(&mixed(5000)).unwrap();
 let z=t.path().join("a.zip");create(&[d],&z,&Settings::default(),"",&job()).unwrap();let v=plain(&z,"d/a.txt","").unwrap();assert!(v.len()==5003&&v[3..]==mixed(5000));
}
