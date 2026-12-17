; VB-CABLE is a VB-Audio product, donationware (www.vb-cable.com). It is included
; unchanged, from src-tauri/vbcable, which scripts/fetch-vbcable.ps1 fills.
!define HUSHY_WINDOWS_DIR "${__FILEDIR__}"

!macro NSIS_HOOK_POSTINSTALL
  ; Exit code 1 means no virtual cable is installed.
  ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --has-cable' $0
  ${If} $0 = 1
    MessageBox MB_YESNO|MB_ICONQUESTION "Hushy needs a virtual cable so that other apps can hear it.$\r$\n$\r$\nInstall VB-CABLE now? It is made by VB-Audio (www.vb-cable.com). VB-CABLE is a donationware, all participations are welcome.$\r$\n$\r$\nWindows asks for administrator rights." /SD IDNO IDNO hushy_cable_done
    InitPluginsDir
    SetOutPath "$PLUGINSDIR\vbcable"
    File /r "${HUSHY_WINDOWS_DIR}\..\vbcable\*.*"
    ExecShellWait "runas" "$PLUGINSDIR\vbcable\VBCABLE_Setup_x64.exe"
    SetOutPath "$INSTDIR"
    MessageBox MB_OK|MB_ICONINFORMATION "If you installed VB-CABLE, restart your computer before you use Hushy." /SD IDOK
  ${EndIf}
  hushy_cable_done:
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --restore-microphone'
  ; "Start when the computer starts", which main.rs registers under this name.
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Hushy"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "Hushy"
!macroend
