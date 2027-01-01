//! ISO 읽기. UDF 1.x(윈도우 설치 이미지, DVD)와 ISO 9660(Joliet, Rock Ridge 이름)을 공개 명세(ECMA-119, ECMA-167)로 직접 읽습니다.
use crate::engine::{Item,Job,checkpoint,clean};
use anyhow::{Context,Result,bail,ensure};
use std::{collections::HashSet,fs::File,io::{self,BufReader,Read}};

const SECTOR:u64=2048;
const MOST:usize=500_000;
/// 파일이 놓인 구간. 위치가 없으면 0으로 채워진 빈 구간입니다.
type Runs=Vec<(Option<u64>,u64)>;
struct Entry{name:String,dir:bool,size:u64,date:String,runs:Runs}
struct Disc<'a>{f:&'a File,len:u64,j:&'a Job}
fn le16(b:&[u8],i:usize)->Result<u64>{Ok(u16::from_le_bytes(b.get(i..i+2).context("ISO 구조가 잘렸습니다")?.try_into()?).into())}
fn le32(b:&[u8],i:usize)->Result<u64>{Ok(u32::from_le_bytes(b.get(i..i+4).context("ISO 구조가 잘렸습니다")?.try_into()?).into())}
fn le64(b:&[u8],i:usize)->Result<u64>{Ok(u64::from_le_bytes(b.get(i..i+8).context("ISO 구조가 잘렸습니다")?.try_into()?))}
fn part(b:&[u8],i:usize,n:usize)->Result<&[u8]>{b.get(i..i.checked_add(n).context("ISO 구조 오류")?).context("ISO 구조가 잘렸습니다")}
fn day(y:i64,v:&[u8])->String{if (1..=12).contains(&v[0]){format!("{y:04}-{:02}-{:02} {:02}:{:02}",v[1-1],v[1],v[2],v[3])}else{String::new()}}

struct Runner<'a>{d:&'a Disc<'a>,v:&'a [(Option<u64>,u64)],at:u64}
impl Read for Runner<'_>{fn read(&mut self,b:&mut[u8])->io::Result<usize>{use std::os::windows::fs::FileExt;
 while self.v.first().is_some_and(|r|r.1==self.at){self.v=&self.v[1..];self.at=0;}
 let Some(&(from,len))=self.v.first()else{return Ok(0)};let n=(b.len() as u64).min(len-self.at)as usize;
 let n=match from{Some(p)=>self.d.f.seek_read(&mut b[..n],p+self.at)?,None=>{b[..n].fill(0);n}};
 if n==0&&!b.is_empty(){return Err(io::ErrorKind::UnexpectedEof.into())}self.at+=n as u64;Ok(n)
}}
impl Disc<'_>{
 fn read(&self,at:u64,n:u64)->Result<Vec<u8>>{self.whole(&vec![(Some(at),n)])}
 /// 폴더와 구조 정보처럼 작아야 하는 내용을 통째로 읽습니다.
 fn whole(&self,v:&Runs)->Result<Vec<u8>>{
  let n=self.fits(v)?;ensure!(n<=64<<20,"ISO 폴더 정보가 너무 큽니다");let mut b=Vec::with_capacity(n as usize);Runner{d:self,v,at:0}.read_to_end(&mut b)?;Ok(b)
 }
 /// 모든 구간이 파일 안에 있는지 확인하고 합친 길이를 돌려줍니다.
 fn fits(&self,v:&Runs)->Result<u64>{let mut all=0u64;for (at,n) in v{
  ensure!(at.is_none_or(|a|a.checked_add(*n).is_some_and(|e|e<=self.len)),"ISO 파일이 잘렸습니다");all=all.checked_add(*n).context("ISO 구조 오류")?;}Ok(all)}
}
fn join(up:&str,name:&str)->Result<String>{ensure!(!name.contains(['/','\\']),"위험하거나 지원하지 않는 경로: {name}");clean(&if up.is_empty(){name.to_owned()}else{format!("{up}/{name}")})}

// ── ISO 9660 ──
/// Rock Ridge의 긴 이름(NM)과 이어지는 영역(CE)을 읽습니다.
fn rock(d:&Disc,mut area:Vec<u8>,block:u64)->Result<(Option<String>,bool)>{
 let mut name=Vec::new();let mut link=false;let mut i=0;let mut hops=0;
 loop{
  let Some(e)=area.get(i..).filter(|e|e.len()>=4&&e[2]>=4&&e[2]as usize<=e.len())else{break};let n=e[2]as usize;
  match &e[..2]{b"NM" if n>5&&e[4]&6==0=>name.extend(&e[5..n]),b"SL"=>link=true,
   b"CE" if n>=28&&hops<32=>{hops+=1;let (at,off,len)=(le32(e,4)?,le32(e,12)?,le32(e,20)?);
    // CE 뒤에 남은 항목도 마저 읽어야 합니다.
    let more=d.read(at*block+off,len)?;let mut rest=area[i+n..].to_vec();while rest.last()==Some(&0){rest.pop();}rest.extend(more);area=rest;i=0;continue}
   b"ST"=>break,_=>()}
  i+=n;
 }
 Ok(((!name.is_empty()).then(||String::from_utf8(name).unwrap_or_else(|e|String::from_utf8_lossy(e.as_bytes()).into_owned())),link))
}
fn iso9660(d:&Disc)->Result<Vec<Entry>>{
 let mut main=None;let mut joliet=None;
 for s in 16..80{let b=d.read(s*SECTOR,SECTOR).context("ISO 헤더 오류")?;if &b[1..6]!=b"CD001"{break}
  match b[0]{1=>{main.get_or_insert(b);}2 if b[88]==0x25&&b[89]==0x2f&&matches!(b[90],0x40|0x43|0x45)=>{joliet.get_or_insert(b);}255=>break,_=>()}}
 let main=main.context("ISO 헤더 오류")?;
 // 긴 한글 이름이 담긴 Joliet를 먼저 쓰고, 없으면 Rock Ridge나 기본 이름을 씁니다.
 let wide=joliet.is_some();let v=joliet.unwrap_or(main);let block=le16(&v,128)?;ensure!(block.is_power_of_two()&&(512..=SECTOR).contains(&block),"ISO 헤더 오류");
 let root=&v[156..190];let mut todo=vec![(String::new(),(le32(root,2)?+u64::from(root[1]))*block,le32(root,10)?)];
 let mut out:Vec<Entry>=vec![];let mut been=HashSet::new();
 while let Some((up,at,n))=todo.pop(){checkpoint(d.j)?;
  ensure!(been.insert(at),"ISO 폴더가 서로 맞물려 있습니다");let b=d.read(at,n)?;let mut i=0;let mut going=false;
  while i<b.len(){let len=b[i]as usize;
   if len==0{i=(i/SECTOR as usize+1)*SECTOR as usize;continue}
   let r=part(&b,i,len)?;i+=len;ensure!(len>=34,"ISO 구조 오류");let k=r[32]as usize;let id=part(r,33,k)?;
   if k==1&&id[0]<2{continue}
   let flags=r[25];let dir=flags&2!=0;ensure!(r[26]==0,"지원하지 않는 ISO 구조입니다 (interleave)");
   let plain=||{let t=String::from_utf8_lossy(id);let t=t.split(';').next().unwrap_or_default();t.trim_end_matches('.').to_owned()};
   let name=if wide{ensure!(k%2==0,"ISO 구조 오류");let t=String::from_utf16_lossy(&id.chunks(2).map(|c|u16::from_be_bytes([c[0],c[1]])).collect::<Vec<_>>());match t.rsplit_once(';'){Some((a,v)) if v.bytes().all(|c|c.is_ascii_digit())=>a.to_owned(),_=>t}}
    else{let (long,link)=rock(d,r.get(33+k+(k+1)%2..).unwrap_or_default().to_vec(),block)?;
     // 리눅스 이미지의 바로가기는 내용이 없으므로 목록에 넣지 않습니다.
     if link{continue}long.unwrap_or_else(plain)};
   let name=join(&up,&name)?;let (at,size)=((le32(r,2)?+u64::from(r[1]))*block,le32(r,10)?);
   if dir{todo.push((name.clone(),at,size));}
   ensure!(out.len()<MOST,"항목 수 제한 초과");
   // 4GB가 넘는 파일은 같은 이름의 항목 여러 개로 이어집니다.
   if going{let e=out.last_mut().filter(|e|e.name==name&&!dir).context("ISO 구조 오류")?;e.size+=size;e.runs.push((Some(at),size));}
   else{out.push(Entry{name,dir,size:if dir{0}else{size},date:day(1900+i64::from(r[18]),&r[19..]),runs:if dir||size==0{vec![]}else{vec![(Some(at),size)]}});}
   going=flags&0x80!=0;
  }
  ensure!(!going,"ISO 구조 오류");
 }
 Ok(out)
}

// ── UDF ──
struct Udf<'a>{d:&'a Disc<'a>,start:u64,size:u64,block:u64}
fn tagged(b:&[u8],want:&[u64])->Result<u64>{
 let t=le16(b,0)?;let sum=part(b,0,16)?.iter().enumerate().filter(|(i,_)|*i!=4).fold(0u8,|a,(_,v)|a.wrapping_add(*v));
 ensure!(want.contains(&t)&&sum==b[4],"UDF 구조 오류");Ok(t)
}
fn cs0(b:&[u8])->Result<String>{match b.first(){
 Some(8)=>Ok(b[1..].iter().map(|c|*c as char).collect()),
 Some(16)=>Ok(String::from_utf16_lossy(&b[1..].chunks_exact(2).map(|c|u16::from_be_bytes([c[0],c[1]])).collect::<Vec<_>>())),
 _=>bail!("UDF 파일명 오류")}}
impl Udf<'_>{
 fn spot(&self,lb:u64,n:u64)->Result<u64>{ensure!(lb<=self.size&&n.div_ceil(self.block)<=self.size-lb,"UDF 구조 오류");Ok(self.start+lb*self.block)}
 fn node(&self,lb:u64)->Result<(u8,Entry)>{
  let b=self.d.read(self.spot(lb,self.block)?,self.block)?;let big=tagged(&b,&[261,266])?==266;
  let size=le64(&b,56)?;let kind=b[27];let (time,ea)=if big{(92,208)}else{(84,168)};let head=ea+8;
  let (skip,n)=(le32(&b,ea)?as usize,le32(&b,ea+4)?as usize);let start=head.checked_add(skip).context("UDF 구조 오류")?;
  let mut runs=vec![];
  match b[34]&7{
   3=>{ensure!(size<=n as u64,"UDF 구조 오류");part(&b,start,n)?;if size>0{runs.push((Some(self.spot(lb,1)?+start as u64),size));}}
   how@(0|1)=>{let step=if how==0{8}else{16};let mut ads=part(&b,start,n)?.to_vec();let mut i=0;let mut left=size;let mut hops=0;
    while i+step<=ads.len()&&left>0{let v=le32(&ads,i)?;let (sort,len,at)=(v>>30,v&0x3fff_ffff,le32(&ads,i+4)?);
     if how==1{ensure!(le16(&ads,i+8)?==0,"지원하지 않는 UDF 구조입니다")}
     i+=step;if len==0{break}
     if sort==3{hops+=1;ensure!(hops<100_000,"UDF 구조 오류");let b=self.d.read(self.spot(at,len)?,len.min(self.block))?;tagged(&b,&[258])?;ads=part(&b,24,le32(&b,20)?as usize)?.to_vec();i=0;continue}
     let n=len.min(left);left-=n;runs.push((if sort==0{Some(self.spot(at,n)?)}else{None},n));}
    ensure!(left==0,"UDF 파일 정보가 잘렸습니다");}
   _=>bail!("지원하지 않는 UDF 구조입니다"),
  }
  let t=part(&b,time,12)?;
  Ok((kind,Entry{name:String::new(),dir:kind==4,size,date:day(le16(t,2)?as i16 as i64,&t[4..]),runs}))
 }
}
fn udf(d:&Disc)->Result<Vec<Entry>>{
 let mut anchor=None;for s in [256,(d.len/SECTOR).saturating_sub(1),(d.len/SECTOR).saturating_sub(257)]{
  if let Ok(b)=d.read(s*SECTOR,512){if tagged(&b,&[2]).is_ok(){anchor=Some(b);break}}}
 let a=anchor.context("UDF 헤더 오류")?;let (n,at)=(le32(&a,16)?,le32(&a,20)?);
 let mut parts=vec![];let mut vol=None;
 for i in 0..(n/SECTOR).min(1024){let b=d.read((at+i)*SECTOR,SECTOR)?;match tagged(&b,&[1,4,5,6,7,8]){Ok(5)=>parts.push((le16(&b,22)?,le32(&b,188)?,le32(&b,192)?)),Ok(6)=>vol=Some(b),Ok(8)|Err(_)=>break,_=>()}}
 let v=vol.context("UDF 헤더 오류")?;let block=le32(&v,212)?;ensure!(block==SECTOR,"지원하지 않는 UDF 구조입니다 (block {block})");
 ensure!(le32(&v,268)?==1&&v[440]==1,"지원하지 않는 UDF 구조입니다 (블루레이 등)");let want=le16(&v,444)?;
 let &(_,start,size)=parts.iter().find(|p|p.0==want).context("UDF 헤더 오류")?;
 let u=Udf{d,start:start*SECTOR,size,block};
 let set=d.read(u.spot(le32(&v,252)?,block)?,block)?;tagged(&set,&[256])?;
 let mut todo=vec![(String::new(),le32(&set,404)?)];let mut out=vec![];let mut been=HashSet::new();
 while let Some((up,lb))=todo.pop(){checkpoint(d.j)?;ensure!(been.insert(lb),"ISO 폴더가 서로 맞물려 있습니다");
  let (kind,e)=u.node(lb)?;ensure!(kind==4,"UDF 구조 오류");let b=d.whole(&e.runs)?;let mut i=0;
  while i+38<=b.len(){let f=&b[i..];tagged(f,&[257])?;let (flags,k,iu)=(f[18],f[19]as usize,le16(f,36)?as usize);
   let n=(38+iu+k).div_ceil(4)*4;i+=n;if flags&12!=0{continue}
   let name=join(&up,&cs0(part(f,38+iu,k)?)?)?;let at=le32(f,24)?;let (kind,mut e)=u.node(at)?;
   // 바로가기와 장치 파일은 넣지 않습니다.
   if !matches!(kind,4|5|0|249){continue}
   e.name=name;if e.dir{todo.push((e.name.clone(),at));e.size=0;e.runs.clear();}
   ensure!(out.len()<MOST,"항목 수 제한 초과");out.push(e);}
 }
 Ok(out)
}
/// 두 방식을 함께 담은 이미지는 UDF 쪽이 완전합니다. 윈도우 설치 이미지의 ISO 9660에는 안내문만 들어 있습니다.
fn entries(d:&Disc)->Result<Vec<Entry>>{
 let mut has=false;for s in 16..80{let Ok(b)=d.read(s*SECTOR,8)else{break};match &b[1..6]{b"NSR02"|b"NSR03"=>{has=true;break}b"CD001"|b"BEA01"|b"BOOT2"|b"CDW02"=>(),_=>break}}
 if has{udf(d)}else{iso9660(d)}
}
pub fn walk(f:&File,j:&Job,mut action:impl FnMut(Item,&mut dyn Read)->Result<()>)->Result<()>{
 let d=Disc{f,len:f.metadata()?.len(),j};
 for e in entries(&d)?{checkpoint(j)?;ensure!(d.fits(&e.runs)?==e.size,"ISO 구조 오류");
  let it=Item{name:e.name,dir:e.dir,size:e.size,packed:(!e.dir).then_some(e.size),method:"ISO".into(),date:e.date,..Default::default()};
  let run=Runner{d:&d,v:&e.runs,at:0};
  if e.size>65536{action(it,&mut BufReader::with_capacity(1<<20,run))?}else{let mut run=run;action(it,&mut run)?}}
 Ok(())
}

#[cfg(test)]
mod tests{
 use crate::engine::*;use std::{io::Read,path::{Path,PathBuf}};
 fn sample(dir:&Path,n:&str)->(PathBuf,Vec<u8>){
  let f=std::fs::File::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/testdata/iso").join(format!("{n}.iso.gz"))).unwrap();
  let mut b=vec![];flate2::read::GzDecoder::new(f).read_to_end(&mut b).unwrap();let p=dir.join(format!("{n}.iso"));std::fs::write(&p,&b).unwrap();(p,b)
 }
 const DOC:&str="한글 폴더/안쪽/긴 이름의 문서 파일입니다 long name.txt";
 #[test]#[allow(non_snake_case)]
 fn ISO를_풀면_이름과_내용이_같다(){
  for n in ["joliet","rock","udf"]{
   let t=tempfile::tempdir().unwrap();let s=Settings::default();let (p,_)=sample(t.path(),n);let l=scan(&p,&s,"",&job()).unwrap_or_else(|e|panic!("{n} {e:#}"));
   let mut names:Vec<_>=l.items.iter().map(|x|(x.name.as_str(),x.dir,x.size)).collect();names.sort();
   assert_eq!(names,[("big.bin",false,300000),("empty.txt",false,0),("빈폴더",true,0),("한글 폴더",true,0),("한글 폴더/안쪽",true,0),(DOC,false,11)],"{n}");
   assert!(l.items[0].date.starts_with("202"),"{n} {}",l.items[0].date);
   let out=t.path().join("out");extract(&l,&out,&Default::default(),&s,"",&job()).unwrap();
   assert_eq!(std::fs::read_to_string(out.join(DOC)).unwrap(),"안녕 ISO\n");assert!(out.join("빈폴더").is_dir());
   assert_eq!(crc32fast::hash(&std::fs::read(out.join("big.bin")).unwrap()),0xce5d4498,"{n}");
   let one=t.path().join("one");extract(&l,&one,&["empty.txt".to_owned()].into(),&s,"",&job()).unwrap();assert_eq!(std::fs::read_dir(&one).unwrap().count(),1);
   verify(&l,&s,"",&job()).unwrap();
  }
 }
 #[test]#[allow(non_snake_case)]
 fn 망가진_ISO는_멈추지_않고_오류를_낸다(){
  let s=Settings::default();let t=tempfile::tempdir().unwrap();
  for n in ["joliet","rock","udf"]{let (p,b)=sample(t.path(),n);
   std::fs::write(&p,&b[..b.len()/2]).unwrap();assert!(scan(&p,&s,"",&job()).and_then(|l|verify(&l,&s,"",&job())).is_err(),"{n} 잘린 파일");
   // 구조 영역을 이곳저곳 바꿔도 프로그램이 죽거나 끝없이 돌지 않아야 한다.
   let places:Vec<usize>=(32768..b.len()).filter(|i|b[*i]!=0&&i%2048<400).collect();
   for k in 0..400{let mut c=b.clone();for m in 0..3{let i=places[(k*7919+m*104729)%places.len()];c[i]=c[i].wrapping_add((k%255)as u8+1);}std::fs::write(&p,&c).unwrap();let _=scan(&p,&s,"",&job()).and_then(|l|verify(&l,&s,"",&job()));}
  }
  let p=t.path().join("x.iso");std::fs::write(&p,b"not an iso").unwrap();let e=crate::flow::explain(&scan(&p,&s,"",&job()).err().unwrap());assert!(e.contains("손상"),"{e}");
 }
}
