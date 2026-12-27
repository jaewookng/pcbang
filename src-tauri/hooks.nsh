; What the installer does beside copying files. The rules about games are kept by a Windows service, the guard, and not
; by the window. pcbang-guard.exe sets up its services and takes them away: src-tauri/guard/src/service.rs.
;
; Files of the services and of the window are in use for as long as those run, so all of them end before anything is
; replaced or deleted.
!macro END_EVERYTHING
  ${If} ${FileExists} "$INSTDIR\pcbang-guard.exe"
    nsExec::Exec '"$INSTDIR\pcbang-guard.exe" stop'
    Pop $0
    ${If} $0 != 0
      MessageBox MB_OK|MB_ICONSTOP "PC Bang does not end. Restart the PC and try again." /SD IDOK
      SetErrorLevel 4
      Quit
    ${EndIf}
  ${EndIf}
  nsExec::Exec 'taskkill /f /im pcbang.exe'
  Pop $0
  ${If} $0 == 0
    Sleep 1000
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  ; A service runs with all rights, so only administrators may be able to change its files.
  ${If} $INSTDIR != "$PROGRAMFILES64\${PRODUCTNAME}"
    MessageBox MB_OK|MB_ICONINFORMATION "PC Bang goes into $PROGRAMFILES64\${PRODUCTNAME}, because only administrators can change what is there." /SD IDOK
    StrCpy $1 $INSTDIR
    StrCpy $INSTDIR "$PROGRAMFILES64\${PRODUCTNAME}"
    SetOutPath $INSTDIR
    RMDir $1 ; if it is empty
  ${EndIf}
  !insertmacro END_EVERYTHING
  RMDir /r "$INSTDIR\server" ; other versions have other files. What the counter knows is elsewhere
!macroend

; For a home where the counter runs on this PC: phones and other PCs reach it through the Windows firewall. The rule
; lets in the home network, and Tailscale for when they are on different networks: its addresses are in 100.64.0.0/10.
; The port is the one in src-tauri/guard/src/address.rs.
!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec 'netsh advfirewall firewall delete rule name="PC Bang"'
  Pop $0
  nsExec::Exec 'netsh advfirewall firewall add rule name="PC Bang" dir=in action=allow protocol=TCP localport=8787 remoteip=localsubnet,100.64.0.0/10 program="$INSTDIR\server\python.exe"'
  Pop $0
  nsExec::Exec '"$INSTDIR\pcbang-guard.exe" install'
  Pop $0
  ${If} $0 != 0
    ReadEnvStr $1 ProgramData
    MessageBox MB_OK|MB_ICONSTOP "PC Bang is installed, but the service that keeps to the rules does not start. Restart the PC and run this installer again. What went wrong is in $1\PC Bang\setup.log." /SD IDOK
    SetErrorLevel 5
  ${EndIf}
!macroend

; An uninstaller moves into a folder for temporary files before it begins. Only an installer with a newer version runs
; it in place, and then everything about this PC is kept.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $EXEDIR == $INSTDIR
    !insertmacro END_EVERYTHING
  ${Else}
    nsExec::Exec '"$INSTDIR\pcbang-guard.exe" may-i-go'
    Pop $0
    ${If} $0 == 3
      MessageBox MB_OK|MB_ICONSTOP "This PC belongs to a counter. An adult can let it go there: open the seat, then PC, then Let this PC go." /SD IDOK
      SetErrorLevel 3
      Quit
    ${EndIf}
    !insertmacro END_EVERYTHING
    ${If} $DeleteAppDataCheckboxState == 1
      nsExec::Exec '"$INSTDIR\pcbang-guard.exe" remove --all'
    ${Else}
      nsExec::Exec '"$INSTDIR\pcbang-guard.exe" remove'
    ${EndIf}
    Pop $0
    nsExec::Exec 'netsh advfirewall firewall delete rule name="PC Bang"'
    Pop $0
  ${EndIf}
!macroend
