# Windows 11 첫 우클릭 메뉴('ONGI ZIP >')를 등록하거나 해제한다. 인증서 저장소는 바꾸지 않는다.
#   등록·다시 적용: powershell -ExecutionPolicy Bypass -File OngiZipMenu.ps1
#   해제:          powershell -ExecutionPolicy Bypass -File OngiZipMenu.ps1 -Remove
param([switch]$Remove,[switch]$NoRestart)
$ErrorActionPreference='Stop'
$name='ONGI.Zip.Explorer'
$dir=$PSScriptRoot
$msix=Join-Path $dir 'OngiZipMenu.msix'
$code=0
function Installed {@(Get-AppxPackage -Name $name)}
# 패키지가 메뉴 DLL을 읽는 폴더. 알 수 없으면 빈 값이다.
function Location($package){
 try{
  $null=[Windows.Management.Deployment.PackageManager,Windows.Management.Deployment,ContentType=WindowsRuntime]
  $found=[Windows.Management.Deployment.PackageManager]::new().FindPackageForUser('',$package.PackageFullName)
  return [string]$found.EffectiveExternalPath
 }catch{return ''}
}
try{
 $old=Installed
 if($Remove){
  $old|Remove-AppxPackage
  Write-Host '첫 메뉴 등록을 해제했습니다.'
 }elseif(Test-Path -LiteralPath $msix){
  $sign=Get-AuthenticodeSignature -LiteralPath $msix
  if($sign.Status -ne 'Valid'){throw "이 PC가 패키지 서명을 신뢰하지 않습니다 ($($sign.Status)). 서명 인증서를 먼저 확인하세요."}
  # 같은 버전은 다시 등록해도 폴더가 바뀌지 않으므로 위치가 다른 등록만 먼저 해제한다.
  foreach($p in $old){
   $at=Location $p
   if($at -and $at.TrimEnd('\') -ne $dir.TrimEnd('\')){Remove-AppxPackage -Package $p.PackageFullName}
  }
  Add-AppxPackage -Path $msix -ExternalLocation $dir
  # 게시자가 바뀌면 다른 패키지로 등록되므로 이전 게시자의 패키지를 정리한다.
  Installed|Where-Object{$_.Publisher -ne $sign.SignerCertificate.Subject}|Remove-AppxPackage
  Write-Host '첫 메뉴를 등록했습니다.'
 }elseif($old){
  foreach($p in $old){
   $at=Location $p
   Write-Host "이미 등록되어 있습니다. 메뉴 파일 위치: $at"
   if($at -and $at.TrimEnd('\') -ne $dir.TrimEnd('\')){Write-Warning "등록된 위치가 이 폴더와 다릅니다. 새 OngiZipMenu.dll을 위 폴더에도 넣어야 합니다."}
  }
 }else{throw '서명된 OngiZipMenu.msix가 없어 첫 메뉴를 등록할 수 없습니다.'}
}catch{Write-Host "첫 메뉴 작업 실패: $($_.Exception.Message)";$code=1}
# 메뉴를 띄운 dllhost는 예전 DLL을 한동안 붙잡고 있으므로 이 메뉴를 읽은 것만 끝낸다. 필요하면 Windows가 새로 띄운다.
Get-Process -Name dllhost -ErrorAction SilentlyContinue|Where-Object{
 try{$_.Modules.ModuleName -contains 'OngiZipMenu.dll'}catch{$false}
}|Stop-Process -Force -ErrorAction SilentlyContinue
# 탐색기를 다시 시작해야 새 메뉴 파일을 읽는다. 열려 있던 폴더 창은 닫힌다.
if(!$NoRestart -and !$code){
 Stop-Process -Name explorer -Force -ErrorAction SilentlyContinue
 Start-Sleep -Seconds 2
 if(!(Get-Process -Name explorer -ErrorAction SilentlyContinue)){Start-Process explorer.exe}
}
exit $code
