!include "WordFunc.nsh"

; The x64 package requires the installed Evergreen runtime. Never fetch or
; launch another installer from this hook. Check both official registry scopes.
!define MUI_CUSTOMFUNCTION_GUIINIT MistportCheckWebView

; GUI upgrades can uninstall the previous version on the reinstall page,
; before the install section. Silent installs still need the section hook.
Function MistportCheckWebView
  Push $0
  Push $1
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${VersionCompare} "$0" "0.0.0.0" $1
  ${If} $1 != 1
    ReadRegStr $0 HKCU "SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
    ${VersionCompare} "$0" "0.0.0.0" $1
  ${EndIf}
  ${If} $1 != 1
    MessageBox MB_ICONSTOP|MB_OK "请先从微软安装 WebView2 Runtime，再重新运行此安装程序。$\r$\nInstall the Microsoft WebView2 Runtime before running setup again." /SD IDOK
    SetErrorLevel 2
    Quit
  ${EndIf}
  Pop $1
  Pop $0
FunctionEnd

!macro NSIS_HOOK_PREINSTALL
  Call MistportCheckWebView
!macroend
