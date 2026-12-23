param([string]$Certificate)
$ErrorActionPreference='Stop'
Set-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
$stage='target\installer'
$payload="$stage\identity"
New-Item -ItemType Directory -Path $payload -Force |Out-Null
$kit=(Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\makeappx.exe'|Sort-Object FullName -Descending|Select-Object -First 1).DirectoryName
$vc=Get-ChildItem 'C:\Program Files\Microsoft Visual Studio\*\*\VC\Auxiliary\Build\vcvars64.bat'|Select-Object -First 1 -ExpandProperty FullName
$cl='call "'+$vc+'" >nul && cl.exe /nologo /utf-8 /std:c++17 /O2 /EHsc /MT /LD /Fo:target\installer\Menu.obj installer\Menu.cpp /link /EXPORT:DllGetClassObject /EXPORT:DllCanUnloadNow /OUT:target\installer\OngiZipMenu.dll /IMPLIB:target\installer\Menu.lib advapi32.lib shlwapi.lib shell32.lib ole32.lib runtimeobject.lib'
& cmd.exe /d /c $cl
if($LASTEXITCODE){throw '메뉴 컴파일 실패'}
Copy-Item -LiteralPath 'src\ongi.png','installer\AppxManifest.xml' -Destination $payload -Force
& "$kit\makeappx.exe" pack /o /d $payload /nv /p "$stage\OngiZipMenu.msix"
if($LASTEXITCODE){throw '메뉴 패키지 오류'}
if($Certificate){
 & "$kit\signtool.exe" sign /fd SHA256 /sha1 $Certificate "$stage\OngiZipMenu.msix"
 if($LASTEXITCODE){throw '서명 오류'}
}
