; Files of the server are in use for as long as the app runs, so both end before anything is replaced
; or deleted. Time and sales are kept.
!macro END_THE_APP
  nsExec::Exec 'taskkill /f /im pcbang.exe'
  Pop $0
  ${If} $0 == 0
    Sleep 1000
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro END_THE_APP
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro END_THE_APP
!macroend

; The iPad reaches the counter on this PC through the Windows firewall. The rule lets in the home
; network, and Tailscale for when the two are on different networks: its addresses are in 100.64.0.0/10.
; The port is the one in src/server.rs.
!macro NSIS_HOOK_POSTINSTALL
  ; Version 0.2.0 could be told to start with Windows. This one never does.
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "PC Bang"
  DeleteRegValue HKLM "Software\Microsoft\Windows\CurrentVersion\Run" "PC Bang"
  nsExec::Exec 'netsh advfirewall firewall delete rule name="PC Bang"'
  Pop $0
  nsExec::Exec 'netsh advfirewall firewall add rule name="PC Bang" dir=in action=allow protocol=TCP localport=8787 remoteip=localsubnet,100.64.0.0/10 program="$INSTDIR\server\python.exe"'
  Pop $0
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  nsExec::Exec 'netsh advfirewall firewall delete rule name="PC Bang"'
  Pop $0
!macroend
