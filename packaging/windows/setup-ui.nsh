LangString Art ${LANG_ENGLISH} "en"
LangString Art ${LANG_SIMPCHINESE} "zh"
LangString Browse ${LANG_ENGLISH} "Browse…"
LangString Browse ${LANG_SIMPCHINESE} "更改目录"
LangString Agree ${LANG_ENGLISH} "I agree to the"
LangString Agree ${LANG_SIMPCHINESE} "我已阅读并同意"
LangString Terms ${LANG_ENGLISH} "Apache 2.0 license"
LangString Terms ${LANG_SIMPCHINESE} "《Apache 2.0 许可协议》"
LangString Running ${LANG_ENGLISH} "DanQing is running. Save your work first.$\r$\n$\r$\nOK closes DanQing and continues. Cancel exits setup."
LangString Running ${LANG_SIMPCHINESE} "丹青正在运行，请先保存作品。$\r$\n$\r$\n点击“确定”关闭丹青并继续，或点击“取消”退出安装。"
LangString Busy ${LANG_ENGLISH} "Please close DanQing manually, then retry or cancel installation."
LangString Busy ${LANG_SIMPCHINESE} "无法确认丹青已退出。请手动关闭丹青后重试，或取消安装。"
LangString Working ${LANG_ENGLISH} "Installing DanQing…"
LangString Working ${LANG_SIMPCHINESE} "正在安装丹青…"
LangString SetupStopped ${LANG_ENGLISH} "Installation stopped before completion. Close DanQing, check disk space and folder permissions, then run setup again."
LangString SetupStopped ${LANG_SIMPCHINESE} "安装已中止，未能完成。请关闭丹青，检查磁盘空间和目录写入权限后重新安装。"
LangString Ready ${LANG_ENGLISH} "DanQing is ready"
LangString Ready ${LANG_SIMPCHINESE} "丹青已安装完成"
LangString LaunchFailed ${LANG_ENGLISH} "DanQing was installed but could not start. Open it manually from $INSTDIR."
LangString LaunchFailed ${LANG_SIMPCHINESE} "丹青已安装，但启动失败。请从安装目录手动打开：$INSTDIR"
LangString Launch ${LANG_ENGLISH} "Launch DanQing"
LangString Launch ${LANG_SIMPCHINESE} "运行丹青"

Var Panel
Var Background
Var Action
Var ActionImage
Var PathEdit
Var Consent
Var DesktopOption
Var LaunchOption
Var LaunchRequested
Var BodyFont
Var HeadingFont

!define PAPER F4EFE6
!define INK 442E27

Function CheckRunning
  check:
  nsExec::Exec /TIMEOUT=15000 '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -Command "if (Get-Process -Name danqing -ErrorAction SilentlyContinue) { exit 10 }; exit 0"'
  Pop $0
  StrCmp $0 0 done
  StrCmp $0 10 0 busy
  MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION|MB_DEFBUTTON2 "$(Running)" /SD IDCANCEL IDCANCEL cancel
  ; Request normal window close. Never kill the process if saving takes longer.
  nsExec::Exec /TIMEOUT=15000 '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -Command "$$apps = Get-Process -Name danqing -ErrorAction SilentlyContinue; foreach ($$app in $$apps) { [void]$$app.CloseMainWindow() }; foreach ($$app in $$apps) { if (-not $$app.WaitForExit(8000)) { exit 1 } }; exit 0"'
  Pop $0
  StrCmp $0 0 check
  busy:
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(Busy)" /SD IDCANCEL IDRETRY check
  cancel:
  SetErrorLevel 2
  Quit
  done:
FunctionEnd

!macro HideControl id
  GetDlgItem $0 $HWNDPARENT ${id}
  ShowWindow $0 ${SW_HIDE}
!macroend

Function HideWizard
  !insertmacro HideControl 1
  !insertmacro HideControl 2
  !insertmacro HideControl 3
  !insertmacro HideControl 1034
  !insertmacro HideControl 1036
  !insertmacro HideControl 1035
  !insertmacro HideControl 1037
  !insertmacro HideControl 1038
  !insertmacro HideControl 1039
  !insertmacro HideControl 1045
  !insertmacro HideControl 1028
  !insertmacro HideControl 1256
FunctionEnd

Function DrawPanel
  Call HideWizard
  System::Call 'user32::SetWindowPos(p $Panel,p 0,i 0,i 0,i 680,i 478,i 0)'
  SetCtlColors $Panel ${INK} ${PAPER}
  System::Call 'user32::CreateWindowExW(i 0,w "STATIC",w "",i 0x5000000E,i 0,i 0,i 680,i 340,p $Panel,p 0,p 0,p 0)p.r0'
  ${NSD_SetBitmap} $0 "$PLUGINSDIR\header-$(Art).bmp" $Background
FunctionEnd

!macro Style handle
  SendMessage ${handle} ${WM_SETFONT} $BodyFont 1
  SetCtlColors ${handle} ${INK} ${PAPER}
!macroend

!macro PictureButton x width name callback handle bitmap
  nsDialogs::CreateControl BUTTON ${DEFAULT_STYLES}|${WS_TABSTOP}|${BS_BITMAP}|${BS_FLAT} 0 ${x} 404 ${width} 46 "${name}"
  Pop ${handle}
  ${NSD_SetBitmap} ${handle} "$PLUGINSDIR\btn-${name}-$(Art).bmp" ${bitmap}
  SendMessage ${handle} ${BM_SETIMAGE} 0 ${bitmap}
  ${NSD_OnClick} ${handle} ${callback}
!macroend

Function Advance
  Pop $0
  Call AdvancePage
FunctionEnd

Function AdvancePage
  System::Call 'user32::PostMessageW(p $HWNDPARENT,i 0x408,p 1,p 0)'
FunctionEnd

Function BrowseFolder
  Pop $0
  ${NSD_GetText} $PathEdit $0
  nsDialogs::SelectFolderDialog "$(Browse)" "$0"
  Pop $0
  StrCmp $0 error +2
  ${NSD_SetText} $PathEdit "$0"
FunctionEnd

Function ViewLicense
  Pop $0
  ExecShell "open" "$SYSDIR\notepad.exe" '"$PLUGINSDIR\LICENSE.txt"'
FunctionEnd

Function ToggleConsent
  Pop $0
  ${NSD_GetState} $Consent $0
  EnableWindow $Action $0
  SendMessage $Action ${BM_SETIMAGE} 0 0
  ${NSD_FreeBitmap} $ActionImage
  ${If} $0 == 1
    ${NSD_SetBitmap} $Action "$PLUGINSDIR\btn-install-$(Art).bmp" $ActionImage
  ${Else}
    ${NSD_SetBitmap} $Action "$PLUGINSDIR\btn-install-disabled-$(Art).bmp" $ActionImage
  ${EndIf}
  SendMessage $Action ${BM_SETIMAGE} 0 $ActionImage
FunctionEnd

Function SetupPage
  SetAutoClose true
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File "/oname=LICENSE.txt" "${PAYLOAD}\LICENSE"
  File "ui\header-*.bmp"
  File "ui\btn-install*.bmp"
  File "ui\btn-finish*.bmp"
  File "ui\btn-reveal*.bmp"
  CreateFont $BodyFont "Microsoft YaHei UI" 10
  CreateFont $HeadingFont "Microsoft YaHei UI" 15 700
  ; Match the artwork's client area, accounting for the window frame.
  System::Call 'user32::GetWindowLongW(p $HWNDPARENT,i -16)i.r0'
  System::Call '*(i 0,i 0,i 680,i 478)p.r1'
  System::Call 'user32::AdjustWindowRect(p r1,i r0,i 0)'
  System::Call '*$1(i.r2,i.r3,i.r4,i.r5)'
  System::Free $1
  IntOp $4 $4 - $2
  IntOp $5 $5 - $3
  System::Call 'user32::SetWindowPos(p $HWNDPARENT,p 0,i 0,i 0,i r4,i r5,i 6)'
  nsDialogs::Create 1044
  Pop $Panel
  Call DrawPanel
  ${NSD_CreateDirRequest} 40 349 495 30 "$INSTDIR"
  Pop $PathEdit
  SendMessage $PathEdit ${WM_SETFONT} $BodyFont 1
  SendMessage $PathEdit 0xD3 3 0x00080008
  ${NSD_CreateButton} 545 348 95 32 "$(Browse)"
  Pop $0
  SendMessage $0 ${WM_SETFONT} $BodyFont 1
  ${NSD_OnClick} $0 BrowseFolder
  ${NSD_CreateCheckbox} 40 396 122 24 "$(Agree)"
  Pop $Consent
  !insertmacro Style $Consent
  ${NSD_Check} $Consent
  ${NSD_OnClick} $Consent ToggleConsent
  ${NSD_CreateLink} 162 396 210 24 "$(Terms)"
  Pop $0
  SendMessage $0 ${WM_SETFONT} $BodyFont 1
  SetCtlColors $0 B42C1C ${PAPER}
  ${NSD_OnClick} $0 ViewLicense
  ${NSD_CreateCheckbox} 40 428 300 24 "$(DeskShortcut)"
  Pop $DesktopOption
  !insertmacro Style $DesktopOption
  ${NSD_Check} $DesktopOption
  !insertmacro PictureButton 472 168 install Advance $Action $ActionImage
  nsDialogs::Show
  ${NSD_FreeBitmap} $ActionImage
  ${NSD_FreeBitmap} $Background
FunctionEnd

Function SetupLeave
  ${NSD_GetState} $Consent $0
  StrCmp $0 1 +2
  Abort
  ${NSD_GetState} $DesktopOption $DesireDesktopShortcut
  ${NSD_GetText} $PathEdit $INSTDIR
  ${GetRoot} "$INSTDIR" $0
  ${If} $0 == ""
  ${OrIf} $INSTDIR == "$0\"
  ${OrIf} $INSTDIR == "$0"
    MessageBox MB_ICONEXCLAMATION "$(FolderConflict)"
    Abort
  ${EndIf}
  Call CheckDirectory
  Call CheckRunning
FunctionEnd

Function ProgressPage
  StrCpy $Panel $mui.InstFilesPage
  Call DrawPanel
  ShowWindow $mui.InstFilesPage.Log ${SW_HIDE}
  ShowWindow $mui.InstFilesPage.ShowLogButton ${SW_HIDE}
  ShowWindow $mui.InstFilesPage.Text ${SW_HIDE}
  System::Call 'user32::CreateWindowExW(i 0,w "STATIC",w "$(Working)",i 0x50000001,i 40,i 361,i 600,i 34,p $Panel,p 0,p 0,p 0)p.r0'
  SetCtlColors $0 ${INK} ${PAPER}
  SendMessage $0 ${WM_SETFONT} $HeadingFont 1
  StrCpy $0 $mui.InstFilesPage.ProgressBar
  System::Call 'user32::SetWindowPos(p r0,p 0,i 56,i 414,i 568,i 10,i 0)'
  System::Call 'user32::GetWindowLongW(p r0,i -16)i.r1'
  IntOp $1 $1 | 8
  System::Call 'user32::SetWindowLongW(p r0,i -16,i r1)'
  System::Call 'uxtheme::SetWindowTheme(p r0,w "",w "")'
  SendMessage $0 0x2001 0 0xDADFEB ; PBM_SETBKCOLOR (COLORREF)
  SendMessage $0 0x409 0 0x2037CB ; PBM_SETBARCOLOR
  SendMessage $0 0x40A 1 25 ; PBM_SETMARQUEE
FunctionEnd

Function ProgressLeave
  SendMessage $mui.InstFilesPage.ProgressBar 0x40A 0 0 ; stop marquee
  ; The native Cancel button is hidden on this page, including after Abort.
  IfAbort 0 done
  MessageBox MB_OK|MB_ICONSTOP "$(SetupStopped)" /SD IDOK
  SetErrorLevel 2
  Quit
  done:
FunctionEnd

Function Reveal
  Pop $0
  ExecShell open "$INSTDIR"
FunctionEnd

Function CompletePage
  ${NSD_FreeBitmap} $Background
  nsDialogs::Create 1044
  Pop $Panel
  Call DrawPanel
  ${NSD_CreateLabel} 40 357 600 34 "$(Ready)"
  Pop $0
  SetCtlColors $0 ${INK} ${PAPER}
  SendMessage $0 ${WM_SETFONT} $HeadingFont 1
  ${NSD_CreateCheckbox} 40 414 240 26 "$(Launch)"
  Pop $LaunchOption
  !insertmacro Style $LaunchOption
  ${NSD_Check} $LaunchOption
  !insertmacro PictureButton 318 156 reveal Reveal $8 $9
  !insertmacro PictureButton 490 150 finish FinishSetup $Action $ActionImage
  nsDialogs::Show
  ${NSD_FreeBitmap} $9
  ${NSD_FreeBitmap} $ActionImage
  ${NSD_FreeBitmap} $Background
FunctionEnd

; Capture the choice while the page is alive and prevent duplicate launches.
Function FinishSetup
  Pop $0
  EnableWindow $Action 0
  ${NSD_GetState} $LaunchOption $LaunchRequested
  HideWindow
  Call AdvancePage
FunctionEnd

Function .onInstSuccess
  ${If} $LaunchRequested == ${BST_CHECKED}
    SetOutPath "$INSTDIR"
    ClearErrors
    Exec '"$INSTDIR\danqing.exe"'
    IfErrors 0 done
    MessageBox MB_OK|MB_ICONEXCLAMATION "$(LaunchFailed)" /SD IDOK
  ${EndIf}
  done:
FunctionEnd
