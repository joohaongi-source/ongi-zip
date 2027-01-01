//! 오류가 "암호 때문인지" 가려 냅니다. 압축 엔진은 바꾸지 않고 결과만 해석합니다.
use std::{fmt,fs::File,io::{self,ErrorKind},path::{Path,PathBuf}};
use anyhow::Error;
use sevenz_rust2 as sz;
use zip::result::ZipError;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Kind{
 /// 암호 없이 열려고 했습니다.
 Needed,
 /// 암호가 틀렸습니다.
 Wrong,
 /// 암호가 틀렸거나 파일이 손상됐습니다. 7Z와 옛 ZIP 암호는 둘을 구별할 정보가 없습니다.
 Unsure,
}
/// 오류에 덧붙이는 표시. 화면은 downcast_ref::<Ask>()로 확인합니다.
#[derive(Clone,Debug)]
pub struct Ask{pub path:PathBuf,pub kind:Kind}
impl fmt::Display for Ask{fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{f.write_str(self.note())}}
impl Ask{
 pub fn note(&self)->&'static str{match self.kind{
  Kind::Needed=>"암호가 걸린 압축파일입니다. 암호를 입력하세요.",
  Kind::Wrong=>"암호가 맞지 않습니다. 다시 입력하세요.",
  Kind::Unsure=>"암호가 맞지 않는 것 같습니다. 다시 입력하세요.\n맞는 암호인데도 계속 나오면 파일이 손상됐을 수 있습니다.",
 }}
}
/// 암호 때문에 생긴 오류이면 표시를 붙이고, 아니면 그대로 돌려줍니다.
pub fn mark(e:Error,path:&Path,pw:&str)->Error{
 if e.downcast_ref::<Ask>().is_some(){return e}
 match judge(&e,path,pw){Some(kind)=>e.context(Ask{path:path.into(),kind}),None=>e}
}
/// 암호가 걸린 항목이 있는데 암호가 비어 있으면, 앞쪽 파일을 푸느라 기다리지 않고 바로 알립니다.
pub fn need(l:&crate::engine::List,sel:&std::collections::BTreeSet<String>,pw:&str)->anyhow::Result<()>{
 anyhow::ensure!(!pw.is_empty()||!l.items.iter().any(|x|x.attr=="암호화"&&crate::engine::wanted(x,sel)),ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED));Ok(())
}
/// 고른 항목을 풀려면 암호가 필요한데 아직 받지 못했는지.
pub fn locked(l:&crate::engine::List,sel:&std::collections::BTreeSet<String>,pw:&str)->bool{
 need(l,sel,pw).is_err()||pw.is_empty()&&crate::engine::kind(&l.path)=="7z"&&encrypted(&l.path,"")
}
fn judge(e:&Error,path:&Path,pw:&str)->Option<Kind>{
 let mut broken=false;
 for x in e.chain(){
  match x.downcast_ref::<ZipError>(){
   Some(ZipError::InvalidPassword)=>return Some(Kind::Wrong),
   Some(ZipError::UnsupportedArchive(t)) if *t==ZipError::PASSWORD_REQUIRED=>return Some(Kind::Needed),
   _=>(),
  }
  match x.downcast_ref::<sz::Error>(){
   Some(sz::Error::PasswordRequired)=>return Some(Kind::Needed),
   Some(sz::Error::MaybeBadPassword(_))=>return Some(Kind::Unsure),
   Some(sz::Error::ChecksumVerificationFailed)=>broken=true,
   _=>(),
  }
  if let Some(io)=x.downcast_ref::<io::Error>(){
   broken|=matches!(io.kind(),ErrorKind::InvalidData|ErrorKind::InvalidInput|ErrorKind::UnexpectedEof)
    ||io.get_ref().is_some_and(|v|matches!(v.downcast_ref::<sz::Error>(),Some(sz::Error::ChecksumVerificationFailed)));
  }
 }
 // 내용이 깨져 보일 때는 실제로 암호가 걸린 파일인지 확인한 뒤에만 다시 묻습니다.
 (broken&&!pw.is_empty()&&encrypted(path,pw)).then_some(Kind::Unsure)
}
fn encrypted(path:&Path,pw:&str)->bool{
 if crate::engine::kind(path)=="rar"{return crate::rar::locked(path)}
 let Ok(f)=File::open(path)else{return false};
 if crate::engine::kind(path)=="7z"{
  sz::ArchiveReader::new(f,sz::Password::from(pw)).is_ok_and(|a|(0..a.archive().files.len()).any(|i|a.archive().is_file_encrypted(i)))
 }else{
  zip::ZipArchive::new(f).is_ok_and(|mut a|(0..a.len()).any(|i|a.by_index_raw(i).is_ok_and(|e|e.encrypted())))
 }
}

#[cfg(test)]
mod tests{
 use super::*;use crate::engine::*;
 fn sample(n:&str)->PathBuf{Path::new(env!("CARGO_MANIFEST_DIR")).join("src/testdata").join(n)}
 fn run(p:&Path,pw:&str)->Option<Kind>{
  let (s,j)=(Settings::default(),job());let out=tempfile::tempdir().unwrap();
  let r=scan(p,&s,pw,&j).and_then(|l|extract(&l,out.path(),&Default::default(),&s,pw,&j));
  if r.is_err(){assert_eq!(std::fs::read_dir(out.path()).unwrap().count(),0,"실패한 풀기가 파일을 남김");}
  r.err().and_then(|e|mark(e,p,pw).downcast_ref::<Ask>().map(|a|a.kind))
 }
 const LOCKED:[&str;5]=["zipcrypto.zip","aes.zip","content.7z","header.7z","stored.7z"];
 #[test]fn empty_password_is_reported_as_needed(){for f in LOCKED{assert_eq!(run(&sample(f),""),Some(Kind::Needed),"{f}");}}
 #[test]fn wrong_password_is_asked_again(){
  for f in LOCKED{for pw in ["wrong","틀린 암호","ONGI123"]{assert!(matches!(run(&sample(f),pw),Some(Kind::Wrong|Kind::Unsure)),"{f} {pw}");}}
 }
 #[test]fn right_password_needs_no_question(){for f in LOCKED{assert_eq!(run(&sample(f),"ongi123"),None,"{f}");}}
 #[test]fn damaged_plain_archive_never_asks(){
  let t=tempfile::tempdir().unwrap();
  for f in ["plain.7z","plain.zip"]{
   let mut b=std::fs::read(sample(f)).unwrap();for x in &mut b[60..75]{*x^=0x5a;}
   let p=t.path().join(f);std::fs::write(&p,b).unwrap();
   let (s,j)=(Settings::default(),job());
   for pw in ["","ongi123"]{
    let e=scan(&p,&s,pw,&j).and_then(|l|verify(&l,&s,pw,&j)).expect_err(f);
    assert!(mark(e,&p,pw).downcast_ref::<Ask>().is_none(),"{f}");
   }
  }
 }
 #[test]fn cancel_is_not_a_password_problem(){
  let e=Error::from(std::io::Error::other("작업이 취소되었습니다."));
  assert!(mark(e,&sample("content.7z"),"x").downcast_ref::<Ask>().is_none());
 }
}
