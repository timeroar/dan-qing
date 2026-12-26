Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"
!include "FileFunc.nsh"

; Required defines from the build script:
;   APP_VERSION, APP_VERSION_NUMERIC, SETUP_PATH, PAYLOAD, APP_ARCH, ICO_PATH
!ifndef APP_VERSION
  !error "APP_VERSION is required"
!endif
!ifndef APP_VERSION_NUMERIC
  !error "APP_VERSION_NUMERIC is required"
!endif
!ifndef SETUP_PATH
  !error "SETUP_PATH is required"
!endif
!ifndef PAYLOAD
  !error "PAYLOAD is required"
!endif
!ifndef APP_ARCH
  !error "APP_ARCH is required (x64 or arm64)"
!endif
!ifndef ICO_PATH
  !error "ICO_PATH is required"
!endif

!define PRODUCT_NAME "DanQing"
!define PRODUCT_NAME_ZH "丹青"
!define PUBLISHER "timeroar"
!define HOMEPAGE "https://github.com/timeroar/dan-qing"
!define ARP "Software\Microsoft\Windows\CurrentVersion\Uninstall\DanQing-${APP_ARCH}"

Name "${PRODUCT_NAME} ${APP_VERSION} (${APP_ARCH})"
OutFile "${SETUP_PATH}"
InstallDir "$PROGRAMFILES64\DanQing"
InstallDirRegKey HKLM "${ARP}" "InstallLocation"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
ShowInstDetails nevershow
ShowUnInstDetails show

VIProductVersion "${APP_VERSION_NUMERIC}.0"
VIAddVersionKey /LANG=0 "ProductName" "${PRODUCT_NAME}"
VIAddVersionKey /LANG=0 "ProductVersion" "${APP_VERSION}"
VIAddVersionKey /LANG=0 "FileDescription" "DanQing Setup"
VIAddVersionKey /LANG=0 "FileVersion" "${APP_VERSION}"
VIAddVersionKey /LANG=0 "LegalCopyright" "Copyright (c) 2026 timeroar"
VIAddVersionKey /LANG=0 "CompanyName" "${PUBLISHER}"

!define MUI_ICON "${ICO_PATH}"
!define MUI_UNICON "${ICO_PATH}"
!include "nsDialogs.nsh"
!include "WinMessages.nsh"

Page custom SetupPage SetupLeave
!define MUI_PAGE_CUSTOMFUNCTION_SHOW ProgressPage
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE ProgressLeave
!insertmacro MUI_PAGE_INSTFILES
Page custom CompletePage
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"

LangString DeskShortcut ${LANG_ENGLISH} "Create Desktop Shortcut"
LangString DeskShortcut ${LANG_SIMPCHINESE} "创建桌面快捷方式"
LangString FolderConflict ${LANG_ENGLISH} "Choose an empty folder or the existing DanQing install folder."
LangString FolderConflict ${LANG_SIMPCHINESE} "请选择空目录，或已有的丹青安装目录。"
LangString ArchMismatch ${LANG_ENGLISH} "This installer is for ${APP_ARCH} Windows."
LangString ArchMismatch ${LANG_SIMPCHINESE} "此安装包适用于 ${APP_ARCH} Windows。"

Var DesireDesktopShortcut
!include "setup-ui.nsh"

Function .onInit
  StrCpy $DesireDesktopShortcut "1"
  ${If} "${APP_ARCH}" == "x64"
    ${IfNot} ${RunningX64}
      MessageBox MB_ICONSTOP "$(ArchMismatch)"
      Abort
    ${EndIf}
    ; Prefer native x64 Program Files.
    SetRegView 64
  ${ElseIf} "${APP_ARCH}" == "arm64"
    SetRegView 64
  ${EndIf}

  ReadRegStr $0 HKLM "${ARP}" "InstallLocation"
  ${If} $0 != ""
  ${AndIf} ${FileExists} "$0\danqing.exe"
    StrCpy $INSTDIR $0
  ${EndIf}
FunctionEnd

Function CheckDirectory
  ; Allow reuse of a previous DanQing install. Otherwise require empty folder.
  ${If} ${FileExists} "$INSTDIR\danqing.exe"
    Return
  ${EndIf}
  ${If} ${FileExists} "$INSTDIR\DanQing.portable"
    MessageBox MB_ICONEXCLAMATION "$(FolderConflict)" /SD IDOK
    Abort
  ${EndIf}
  FindFirst $0 $1 "$INSTDIR\*"
  ${While} $1 != ""
    ${If} $1 != "."
    ${AndIf} $1 != ".."
      FindClose $0
      MessageBox MB_ICONEXCLAMATION "$(FolderConflict)" /SD IDOK
      Abort
    ${EndIf}
    FindNext $0 $1
  ${EndWhile}
  FindClose $0
FunctionEnd

Section "DanQing" SecApp
  SectionIn RO
  SetShellVarContext all
  SetRegView 64
  ${If} ${Silent}
    Call CheckDirectory
    Call CheckRunning
  ${EndIf}
  SetOutPath "$INSTDIR"
  File /r "${PAYLOAD}\*.*"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateDirectory "$SMPROGRAMS\DanQing"
  CreateShortCut "$SMPROGRAMS\DanQing\DanQing.lnk" "$INSTDIR\danqing.exe" "" "$INSTDIR\danqing.exe" 0
  CreateShortCut "$SMPROGRAMS\DanQing\Uninstall DanQing.lnk" "$INSTDIR\uninstall.exe"

  WriteRegStr HKLM "${ARP}" "DisplayName" "DanQing ${APP_VERSION} (${APP_ARCH})"
  WriteRegStr HKLM "${ARP}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKLM "${ARP}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKLM "${ARP}" "URLInfoAbout" "${HOMEPAGE}"
  WriteRegStr HKLM "${ARP}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${ARP}" "DisplayIcon" "$INSTDIR\danqing.exe"
  WriteRegStr HKLM "${ARP}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKLM "${ARP}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKLM "${ARP}" "NoModify" 1
  WriteRegDWORD HKLM "${ARP}" "NoRepair" 1
  ; Use the packaged size, never walk an existing installation or its junctions.
  SectionGetSize ${SecApp} $0
  WriteRegDWORD HKLM "${ARP}" "EstimatedSize" $0

  ; Custom URL protocol for relay import (trdanqing://)
  WriteRegStr HKLM "Software\Classes\trdanqing" "" "URL:DanQing Protocol"
  WriteRegStr HKLM "Software\Classes\trdanqing" "URL Protocol" ""
  WriteRegStr HKLM "Software\Classes\trdanqing\DefaultIcon" "" "$INSTDIR\danqing.exe,0"
  WriteRegStr HKLM "Software\Classes\trdanqing\shell\open\command" "" '"$INSTDIR\danqing.exe" "%1"'
  ; Repair the legacy per-user override before the first launch after upgrade.
  ReadRegStr $0 HKCU "Software\Classes\trdanqing\shell\open\command" ""
  StrCpy $1 $0 5
  ${If} $1 == '"\\?\'
    WriteRegStr HKCU "Software\Classes\trdanqing\shell\open\command" "" '"$INSTDIR\danqing.exe" "%1"'
  ${EndIf}
SectionEnd

Section -PostDesktop
  ${If} $DesireDesktopShortcut == "1"
    SetShellVarContext all
    CreateShortCut "$DESKTOP\DanQing.lnk" "$INSTDIR\danqing.exe" "" "$INSTDIR\danqing.exe" 0
  ${EndIf}
SectionEnd

Section "Uninstall"
  SetShellVarContext all
  SetRegView 64
  ReadRegStr $0 HKLM "${ARP}" "InstallLocation"
  ${If} $0 != ""
  ${AndIf} $0 != $INSTDIR
    Abort
  ${EndIf}

  Delete "$INSTDIR\danqing.exe"
  Delete "$INSTDIR\uninstall.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\LICENSE-COMMERCIAL.md"
  Delete "$INSTDIR\NOTICE"
  Delete "$INSTDIR\THIRD_PARTY.md"
  Delete "$INSTDIR\REBUILD.md"
  RMDir /r "$INSTDIR\licenses"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\DanQing\DanQing.lnk"
  Delete "$SMPROGRAMS\DanQing\Uninstall DanQing.lnk"
  RMDir "$SMPROGRAMS\DanQing"
  Delete "$DESKTOP\DanQing.lnk"

  DeleteRegKey HKLM "${ARP}"
  DeleteRegKey HKLM "Software\Classes\trdanqing"
SectionEnd
