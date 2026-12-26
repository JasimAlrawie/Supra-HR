; Supra HR - Windows 64-bit NSIS Installer Script
Unicode True
!include "MUI2.nsh"

!ifndef APP_VERSION
  !define APP_VERSION "0.1.0"
!endif
!ifndef SRC_DIR
  !define SRC_DIR "..\dist\SupraHR-Windows-x64-dev"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "..\dist\SupraHR-Setup-x64.exe"
!endif

Name "Supra HR ${APP_VERSION}"
OutFile "${OUT_FILE}"
InstallDir "$PROGRAMFILES64\Supra HR"
InstallDirRegKey HKLM "Software\SupraHR" "InstallDir"
RequestExecutionLevel admin
SetCompressor /SOLID lzma

!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Arabic"

Section "Supra HR" SecMain
  SetOutPath "$INSTDIR"
  File /r "${SRC_DIR}\*.*"

  WriteRegStr HKLM "Software\SupraHR" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\SupraHR" "DisplayName" "Supra HR"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\SupraHR" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\SupraHR" "Publisher" "Supra HR"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\SupraHR" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\Supra HR"
  CreateShortcut "$SMPROGRAMS\Supra HR\Supra HR.lnk" "$INSTDIR\SupraHR.exe"
  CreateShortcut "$DESKTOP\Supra HR.lnk" "$INSTDIR\SupraHR.exe"
SectionEnd

Section "Uninstall"
  Delete "$SMPROGRAMS\Supra HR\Supra HR.lnk"
  RMDir "$SMPROGRAMS\Supra HR"
  Delete "$DESKTOP\Supra HR.lnk"
  RMDir /r "$INSTDIR"
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\SupraHR"
  DeleteRegKey HKLM "Software\SupraHR"
SectionEnd
