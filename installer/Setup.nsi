Unicode True
RequestExecutionLevel admin
ManifestDPIAware true
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
!include "Sections.nsh"
!include "FileFunc.nsh"
!include "WinVer.nsh"

; 쓰는 중인 파일(탐색기가 읽은 메뉴 DLL, 켜져 있는 프로그램)은 지우거나 덮어쓸 수 없으므로 이름을 바꿔 두고 다음 재시작 때 정리한다.
!macro Release FILE
  Delete "$INSTDIR\${FILE}"
  ${If} ${FileExists} "$INSTDIR\${FILE}"
    GetTempFileName $1 "$INSTDIR"
    Delete "$1"
    Rename "$INSTDIR\${FILE}" "$1"
    Delete /REBOOTOK "$1"
    ; 남은 것은 쓰지 않는 예전 파일뿐이라, 지금 다시 시작하자고 묻지 않는다.
    SetRebootFlag false
  ${EndIf}
!macroend

!define APP_NAME "ONGI ZIP"
!define APP_VERSION "0.5.1"
!define MAIN_EXE "ONGI ZIP.exe"
!define ARP_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\ONGI ZIP"

Name "${APP_NAME}"
Caption "${APP_NAME} ${APP_VERSION} 설치"
UninstallCaption "${APP_NAME} 제거"
BrandingText "ONGI ZIP  ·  ${APP_VERSION}"
InstallDir "$PROGRAMFILES64\ONGI\ONGI ZIP"
InstallDirRegKey HKLM "${ARP_KEY}" "InstallLocation"
OutFile "..\dist\ONGI-ZIP-${APP_VERSION}-Setup.exe"
SetCompressor /SOLID lzma

VIProductVersion "${APP_VERSION}.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "ProductVersion" "${APP_VERSION}"
VIAddVersionKey "FileDescription" "온기집 설치 프로그램"
VIAddVersionKey "FileVersion" "${APP_VERSION}"
VIAddVersionKey "LegalCopyright" "ONGI"

!define MUI_ICON "ongi-zip.ico"
!define MUI_UNICON "ongi-zip.ico"
!define MUI_ABORTWARNING

!define MUI_WELCOMEPAGE_TITLE "온기집 설치"
!define MUI_WELCOMEPAGE_TEXT "ONGI ZIP ${APP_VERSION}을 설치합니다.$\r$\n$\r$\n기본 설치 위치는 C:\Program Files\ONGI\ONGI ZIP이며, 다음 단계에서 원하는 폴더로 변경할 수 있습니다.$\r$\n$\r$\n온기집이 켜져 있어도 설치할 수 있습니다. 설치한 뒤 켜져 있던 창을 닫고 다시 열면 새 버전이 나옵니다. 업데이트해도 개인 설정과 파일은 유지됩니다."
!insertmacro MUI_PAGE_WELCOME

!define MUI_DIRECTORYPAGE_TEXT_TOP "설치할 폴더를 확인하거나 [찾아보기] 버튼을 눌러 원하는 폴더로 변경하세요."
!insertmacro MUI_PAGE_DIRECTORY

!define MUI_COMPONENTSPAGE_TEXT_TOP "설치할 항목을 선택하세요. Windows 기본 앱은 바뀌지 않습니다."
!insertmacro MUI_PAGE_COMPONENTS

!insertmacro MUI_PAGE_INSTFILES

!define MUI_FINISHPAGE_TITLE "설치를 마쳤습니다"
!define MUI_FINISHPAGE_TEXT "시작 메뉴에서 ONGI ZIP을 열 수 있습니다.$\r$\n$\r$\n탐색기 메뉴는 환경설정(F5)에서 변경할 수 있습니다."
; 설치 프로그램은 관리자 권한이라 탐색기를 거쳐 보통 권한으로 연다. 그래야 끌어 놓기가 막히지 않는다.
!define MUI_FINISHPAGE_RUN "$WINDIR\explorer.exe"
!define MUI_FINISHPAGE_RUN_PARAMETERS "$\"$INSTDIR\${MAIN_EXE}$\""
!define MUI_FINISHPAGE_RUN_TEXT "ONGI ZIP 실행하기"
!insertmacro MUI_PAGE_FINISH

!define MUI_UNCONFIRMPAGE_TEXT_TOP "온기집과 바로가기, 탐색기 메뉴를 제거합니다. 개인 설정과 직접 만든 파일은 유지됩니다."
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_UNPAGE_FINISH

!insertmacro MUI_LANGUAGE "Korean"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "64비트 Windows가 필요합니다." /SD IDOK
    Abort
  ${EndIf}
  SetShellVarContext all
FunctionEnd

Section "온기집 · 시작 메뉴" SecApp
  SectionIn RO
  SetShellVarContext all
  SetOutPath "$INSTDIR"

  !insertmacro Release "${MAIN_EXE}"
  File "ONGI ZIP.exe"
  !insertmacro Release "OngiZipMenu.dll"
  File "OngiZipMenu.dll"
  File "OngiZipMenu.ps1"
  File "inventory.tsv"
  File "NOTICE.txt"
  File "라이선스.md"
  File "보안 및 라이선스 검토서.md"
  File "사용 설명서.md"
  File "압축 형식별 지원 목록.md"

  CreateDirectory "$SMPROGRAMS\ONGI"
  CreateShortCut "$SMPROGRAMS\ONGI\ONGI ZIP.lnk" "$INSTDIR\${MAIN_EXE}" "" "$INSTDIR\${MAIN_EXE}" 0

  WriteUninstaller "$INSTDIR\Uninstall.exe"

  WriteRegStr HKLM "${ARP_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKLM "${ARP_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKLM "${ARP_KEY}" "Publisher" "ONGI"
  WriteRegStr HKLM "${ARP_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${ARP_KEY}" "DisplayIcon" "$INSTDIR\${MAIN_EXE}"
  WriteRegStr HKLM "${ARP_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKLM "${ARP_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${ARP_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKLM "${ARP_KEY}" "EstimatedSize" "$0"
SectionEnd

Section "바탕 화면 바로가기" SecDesktop
  SetShellVarContext all
  CreateShortCut "$DESKTOP\ONGI ZIP.lnk" "$INSTDIR\${MAIN_EXE}" "" "$INSTDIR\${MAIN_EXE}" 0
SectionEnd

Section "탐색기 우클릭 메뉴 등록" SecShell
  ExecWait '"$INSTDIR\${MAIN_EXE}" --ongi-register' $0
  ; Windows 11 첫 메뉴. 등록하지 못해도 설치를 계속하며 '추가 옵션 표시' 메뉴는 그대로 쓸 수 있다.
  ; 패키지가 없어도 실행한다. 이미 등록된 PC에서 예전 메뉴 DLL을 놓게 해 새 메뉴가 바로 보인다.
  ${If} ${AtLeastBuild} 22000
    !ifdef MENU_PACKAGE
    SetOutPath "$INSTDIR"
    File "OngiZipMenu.msix"
    !endif
    nsExec::ExecToLog '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$INSTDIR\OngiZipMenu.ps1" -NoRestart'
    Pop $0
    ${If} $0 != 0
      DetailPrint "Windows 11 첫 메뉴는 등록하지 못했습니다. '추가 옵션 표시'의 메뉴를 사용할 수 있습니다."
    ${EndIf}
  ${EndIf}
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecApp} "온기집을 설치하고 시작 메뉴에 바로가기를 만듭니다."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "바탕 화면에 온기집 아이콘을 만듭니다."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecShell} "파일과 폴더를 우클릭해 압축하거나 풀 수 있습니다."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  SetShellVarContext all
  IfFileExists "$INSTDIR\${MAIN_EXE}" 0 links
  ExecWait '"$INSTDIR\${MAIN_EXE}" --ongi-unregister' $0
  !insertmacro Release "${MAIN_EXE}"
  links:
  Delete "$SMPROGRAMS\ONGI\ONGI ZIP.lnk"
  RMDir "$SMPROGRAMS\ONGI"
  Delete "$DESKTOP\ONGI ZIP.lnk"
  ${If} ${FileExists} "$INSTDIR\OngiZipMenu.ps1"
    nsExec::ExecToLog '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$INSTDIR\OngiZipMenu.ps1" -Remove -NoRestart'
    Pop $0
  ${EndIf}
  !insertmacro Release "OngiZipMenu.dll"
  Delete "$INSTDIR\OngiZipMenu.ps1"
  Delete "$INSTDIR\OngiZipMenu.msix"
  Delete "$INSTDIR\사용 설명서.md"
  Delete "$INSTDIR\라이선스.md"
  Delete "$INSTDIR\압축 형식별 지원 목록.md"
  Delete "$INSTDIR\보안 및 라이선스 검토서.md"
  Delete "$INSTDIR\inventory.tsv"
  Delete "$INSTDIR\NOTICE.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "${ARP_KEY}"
SectionEnd
