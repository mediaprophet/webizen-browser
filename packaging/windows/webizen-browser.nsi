; Webizen Dual-Stack Native Browser — NSIS Windows Installer
; Copyright (c) 2026 Timothy Charles Holborn (CC-BY-NC-ND-4.0)

!include "MUI2.nsh"

!ifndef APP_VERSION
  !define APP_VERSION "0.1.0-dev"
!endif

!define APP_NAME "Webizen Browser"
!define APP_EXE "webizen-browser.exe"
!define WORKER_EXE "chora-2d-worker.exe"
!define PUBLISHER "Timothy Charles Holborn / Webizen"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\WebizenBrowser"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "..\..\dist\Webizen-Browser-${APP_VERSION}-windows-x64-setup.exe"
InstallDir "$PROGRAMFILES64\Webizen Browser"
InstallDirRegKey HKLM "${UNINSTALL_KEY}" "InstallLocation"
RequestExecutionLevel admin
Unicode True

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\..\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "Webizen Browser (Required)" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"

  File "..\..\target\release\${APP_EXE}"
  File "..\..\workers\chora-2d-worker\target\release\${WORKER_EXE}"
  File "..\..\LICENSE"
  File "..\icons\webizen-browser.svg"

  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Start Menu & Desktop shortcuts
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}"

  ; Register qualia:// URI protocol handler
  WriteRegStr HKCR "qualia" "" "URL:Qualia World Protocol"
  WriteRegStr HKCR "qualia" "URL Protocol" ""
  WriteRegStr HKCR "qualia\shell\open\command" "" '"$INSTDIR\${APP_EXE}" "%1"'

  ; Add/Remove Programs metadata
  WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME} ${APP_VERSION}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKLM "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINSTALL_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\${APP_NAME}.lnk"
  RMDir /r "$SMPROGRAMS\${APP_NAME}"
  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\${WORKER_EXE}"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\webizen-browser.svg"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCR "qualia"
  DeleteRegKey HKLM "${UNINSTALL_KEY}"
SectionEnd
