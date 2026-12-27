; Exercise the production parser without reading either registry hive.
Unicode true
RequestExecutionLevel user
SilentInstall silent
Name "Mistport WebView2 version check"
OutFile "${OUTPUT}"
!include LogicLib.nsh
!include "..\src-tauri\installer-hooks.nsh"

!macro CheckVersion value expected
  StrCpy $0 "${value}"
  Call MistportValidateWebViewVersion
  ${If} $1 != ${expected}
    SetErrorLevel 1
    Quit
  ${EndIf}
!macroend

Section
  !insertmacro CheckVersion "" 0
  !insertmacro CheckVersion "0.0.0.0" 0
  !insertmacro CheckVersion "00.00.00.00" 0
  !insertmacro CheckVersion "oops" 0
  !insertmacro CheckVersion "1x.2.3.4" 0
  !insertmacro CheckVersion "1.0.0.0-dev" 0
  !insertmacro CheckVersion "1..2.3" 0
  !insertmacro CheckVersion ".1.2.3" 0
  !insertmacro CheckVersion "1.2.3." 0
  !insertmacro CheckVersion "1.2.3" 0
  !insertmacro CheckVersion "0.0.0.0.1" 0
  !insertmacro CheckVersion "0.0.0.1" 1
  !insertmacro CheckVersion "159.0.4402.78" 1
  SetErrorLevel 0
SectionEnd
