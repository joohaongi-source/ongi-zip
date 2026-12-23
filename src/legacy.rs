//! 독립적인 ALZ / EGG 제한 읽기. 공개 형식 명세 https://github.com/alkegi/docs (CC0).
//! 암호, 솔리드, 분할, 외부 참조 및 미지원 압축법은 출력 전에 거부합니다.
use crate::engine::{Item,Settings,Job,checkpoint,clean,filename};
use anyhow::{Result,ensure,bail,Context};
use std::{fs::File,io::{self,Read,Seek,SeekFrom,BufReader}};
fn num(r:&mut impl Read,n:usize)->Result<u64>{let mut b=[0;8];r.read_exact(&mut b[..n])?;Ok(u64::from_le_bytes(b))}
fn data(r:&mut impl Read,n:u64)->Result<Vec<u8>>{ensure!(n<=65536,"이름 또는 속성이 너무 깁니다");let mut v=vec![0;n as usize];r.read_exact(&mut v)?;Ok(v)}
struct Checked<R>{inner:R,hash:crc32fast::Hasher,n:u64}
impl<R:Read>Read for Checked<R>{fn read(&mut self,b:&mut[u8])->io::Result<usize>{let n=self.inner.read(b)?;self.hash.update(&b[..n]);self.n+=n as u64;Ok(n)}}
const END:u64=0x08e28222;
pub fn walk(f:File,egg:bool,s:&Settings,j:&Job,mut action:impl FnMut(Item,&mut dyn Read)->Result<bool>)->Result<()>{
 let len=f.metadata()?.len();let mut r=BufReader::new(f);
 if egg{ensure!(num(&mut r,4)?==0x41474745,"EGG 헤더 오류");num(&mut r,2)?;num(&mut r,8)?;ensure!(num(&mut r,4)?==END,"분할·솔리드·암호 EGG 미지원");}
 else{ensure!(num(&mut r,4)?==0x015a4c41,"ALZ 헤더 오류");num(&mut r,4)?;}
 loop{checkpoint(j)?;let tag=num(&mut r,4).context("압축파일 끝 구조 누락")?;
 let (name,dir,size,packed,method,crc);
 if egg{
 if tag==END{break}ensure!(tag==0x0a8590e3,"지원하지 않는 EGG 항목 {tag:X}");
 num(&mut r,4)?;size=num(&mut r,8)?;let mut file=None;let mut folder=false;
 loop{let field=num(&mut r,4)?;if field==END{break}
 let flags=num(&mut r,1)?;let n=num(&mut r,if flags&1!=0{4}else{2})?;let buf=data(&mut r,n)?;
 match field{0x0a8591ac=>{ensure!(flags&0x14==0,"암호화 또는 상대 ID 경로 미지원");let raw=if flags&8==0{&buf[..]}else{buf.get(2..).context("파일명 오류")?};file=Some(filename(raw,&String::from_utf8_lossy(raw),s))},
 0x2c86950b=>{let attr=*buf.get(8).context("EGG 속성 오류")?;ensure!(attr&8==0,"링크 차단");folder=attr&128!=0;},
 0x04c63672=>(),_=>bail!("미지원 EGG 속성 {field:X}")}}
 name=file.context("EGG 파일명 없음")?;dir=folder;
 let next=num(&mut r,4)?;if next==0x02b50c13{method=num(&mut r,1)?;num(&mut r,1)?;ensure!(num(&mut r,4)?==size,"여러 블록 EGG 미지원");packed=num(&mut r,4)?;crc=num(&mut r,4)?;ensure!(num(&mut r,4)?==END,"EGG 블록 헤더 오류")}
 else{r.seek(SeekFrom::Current(-4))?;ensure!(size==0,"EGG 데이터 누락");method=0;packed=0;crc=0;}
 }else{
 if tag==0x015a4c43||tag==0x025a4c43{break}
 ensure!(tag==0x015a4c42,"미지원 ALZ 구조 {tag:X}");let n=num(&mut r,2)?;dir=num(&mut r,1)?&16!=0;num(&mut r,4)?;
 let flag=num(&mut r,1)?;num(&mut r,1)?;ensure!(flag&15==0,"암호화·분할 ALZ 미지원");let width=(flag>>4)as usize;ensure!(matches!(width,0|1|2|4|8),"ALZ 크기 오류");
 if width==0{size=0;packed=0;method=0;crc=0;}else{method=match num(&mut r,1)?{0=>0,2=>1,_=>bail!("ALZ 전용 BZIP 변형 미지원")};num(&mut r,1)?;crc=num(&mut r,4)?;packed=num(&mut r,width)?;size=num(&mut r,width)?;}
 let raw=data(&mut r,n)?;name=filename(&raw,&String::from_utf8_lossy(&raw),s);}
 ensure!(!dir||size==0,"폴더 데이터 오류");let offset=r.stream_position()?;ensure!(offset<=len&&packed<=len-offset,"압축 데이터가 잘렸습니다");
 let label=match method{0=>"Store",1=>"Deflate",2=>"BZIP2",_=>bail!("미지원 EGG 압축법 {method}")};
 let item=Item{name:clean(&name)?,dir,size,packed:Some(packed),crc:format!("{crc:08X}"),method:label.into(),..Default::default()};
 {let part=(&mut r).take(packed);let inner:Box<dyn Read+'_>=match method{1=>Box::new(flate2::read::DeflateDecoder::new(part)),2=>Box::new(bzip2::read::BzDecoder::new(part)),_=>Box::new(part)};
 let mut checked=Checked{inner,hash:crc32fast::Hasher::new(),n:0};if action(item,&mut checked)?{ensure!(checked.n==size&&checked.hash.finalize()==crc as u32,"CRC 또는 파일 크기 불일치");}}
 r.seek(SeekFrom::Start(offset+packed))?;
 } Ok(())
}
