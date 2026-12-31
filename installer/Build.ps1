param([switch]$TestBuild,[switch]$NoBuild)
$ErrorActionPreference='Stop'
Set-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
$version=[regex]::Match((Get-Content 'Cargo.toml' -Raw),'(?m)^version = "([0-9.]+)"').Groups[1].Value
$nsis=Join-Path $env:LOCALAPPDATA 'tauri\NSIS-3.13\makensis.exe'
if(!(Test-Path $nsis)){$nsis=(Get-Command makensis.exe).Source}
$out='target\release-package'
$stage='target\installer'
New-Item -ItemType Directory -Path $stage,$out -Force|Out-Null
if(!$NoBuild){
 if($TestBuild){
   cargo build --release --locked --offline --features installer-qa
   if($LASTEXITCODE){throw '시험 빌드 오류'}
   Copy-Item 'target\release\ongi-zip.exe' "$stage\qa.exe"
 }
 cargo build --release --locked --offline
 if($LASTEXITCODE){throw '빌드 오류'}
}
$metadata=Get-ChildItem 'target\release\build' -Recurse -File -Filter inventory.tsv|Where-Object {$_.FullName -match 'ongi-zip'}|Sort-Object LastWriteTime -Descending|Select-Object -First 1
Copy-Item -LiteralPath $metadata.FullName,(Join-Path $metadata.DirectoryName 'NOTICE.txt') -Destination $stage
# 온기집의 점무늬와 전용 아이콘으로 설치 마법사 왼쪽 패널을 그린다.
Add-Type -AssemblyName System.Drawing
$canvas=[Drawing.Bitmap]::new(191,290,[Drawing.Imaging.PixelFormat]::Format24bppRgb)
$g=[Drawing.Graphics]::FromImage($canvas)
$g.TextRenderingHint=[System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
$g.Clear([Drawing.Color]::FromArgb(248,246,227))
$dots=[Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(216,211,181))
for($y=8;$y -lt 290;$y+=14){for($x=5;$x -lt 191;$x+=14){$g.FillRectangle($dots,$x,$y,1,1)}}
$ico=[Drawing.Image]::FromFile((Resolve-Path 'src\ongi.png').Path)
$g.DrawImage($ico,64,92,64,64)
$font=[Drawing.Font]::new('Segoe UI',15,[Drawing.FontStyle]::Bold)
$center=[Drawing.StringFormat]::new()
$center.Alignment=[Drawing.StringAlignment]::Center
$g.DrawString('ONGI ZIP',$font,[Drawing.Brushes]::MidnightBlue,[Drawing.PointF]::new(96,164),$center)
$canvas.Save((Join-Path (Resolve-Path $stage).Path 'panel.bmp'),[Drawing.Imaging.ImageFormat]::Bmp)
foreach($item in $g,$font,$ico,$center,$dots,$canvas){$item.Dispose()}
# 설치 스크립트가 찾는 파일을 한 폴더에 모은다. DLL과 패키지는 Menu.ps1이 먼저 만든다.
if(!(Test-Path "$stage\OngiZipMenu.dll")){throw 'installer\Menu.ps1을 먼저 실행하세요'}
Copy-Item 'target\release\ongi-zip.exe' "$stage\ONGI ZIP.exe" -Force
Copy-Item 'installer\Register.ps1' "$stage\OngiZipMenu.ps1" -Force
Copy-Item -LiteralPath 'installer\Setup.nsi','src\ongi-zip.ico','라이선스.md','보안 및 라이선스 검토서.md','사용 설명서.md','압축 형식별 지원 목록.md' -Destination $stage -Force
New-Item -ItemType Directory -Path 'target\dist' -Force|Out-Null
$opts=@('/V2',"/DVERSION=$version")
# 서명된 패키지만 넣는다. 서명이 없으면 등록할 수 없다.
if((Test-Path "$stage\OngiZipMenu.msix") -and (Get-AuthenticodeSignature "$stage\OngiZipMenu.msix").SignerCertificate){$opts+='/DMENU_PACKAGE=1'}
if($TestBuild){$opts+="/DQA=$((Resolve-Path $stage).Path)\설치검증"}
& $nsis @opts "$stage\Setup.nsi"
if($LASTEXITCODE){throw '설치본 컴파일 실패'}
if(!$TestBuild){
 Copy-Item 'target\release\ongi-zip.exe' "$out\ONGI-ZIP-Work.exe" -Force
 $inputs=@('Cargo.toml','Cargo.lock','build.rs','src','installer','사용 설명서.md','라이선스.md','압축 형식별 지원 목록.md','보안 및 라이선스 검토서.md','작업계획과 인수인계.md','압축 성능 비교표.md','기능별 검증 결과표.md')
 Compress-Archive -LiteralPath $inputs -DestinationPath "$out\ONGI-ZIP-Work-Source.zip" -Force
 Get-ChildItem $out -File | Get-FileHash |Format-Table -AutoSize
}
