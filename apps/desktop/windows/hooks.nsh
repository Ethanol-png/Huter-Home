; The installer's extra steps for the service, hueterd.
;
; It has to be stopped before its file can be replaced. If it can't be installed
; the app still works for everything that needs no administrator rights, and says
; that the service is missing.

!macro HUETERD COMMAND
  ${If} ${FileExists} "$INSTDIR\hueterd.exe"
    nsExec::Exec '"$INSTDIR\hueterd.exe" ${COMMAND}'
    Pop $0
  ${EndIf}
!macroend

; "Scan with Hueter Home" in the menu of a right-click on a file or a folder.
!define SCAN_FILES "Software\Classes\*\shell\HueterScan"
!define SCAN_FOLDERS "Software\Classes\Directory\shell\HueterScan"

!macro SCAN_MENU KEY
  WriteRegStr HKLM "${KEY}" "" "Scan with Hueter Home"
  WriteRegStr HKLM "${KEY}" "Icon" '"$INSTDIR\huter-home.exe"'
  WriteRegStr HKLM "${KEY}\command" "" '"$INSTDIR\huter-home.exe" --scan "%1"'
!macroend

; The scanner's worker reads hostile files and never needs the network, so Windows
; Firewall is told to give it none. If a file ever took it over, it couldn't send
; anything anywhere.
!define SCANNER_RULE "Hueter Home: no network for the scanner"

!macro SCANNER_OFFLINE_REMOVE
  nsExec::Exec 'netsh advfirewall firewall delete rule name="${SCANNER_RULE}"'
  Pop $0
!macroend

!macro SCANNER_OFFLINE
  !insertmacro SCANNER_OFFLINE_REMOVE
  nsExec::Exec 'netsh advfirewall firewall add rule name="${SCANNER_RULE}" dir=out action=block program="$INSTDIR\hu-scan-worker.exe" profile=any'
  Pop $0
  DetailPrint "scanner offline: $0"
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro HUETERD uninstall
!macroend

!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec '"$INSTDIR\hueterd.exe" install'
  Pop $0
  DetailPrint "hueterd install: $0"
  !insertmacro SCANNER_OFFLINE
  !insertmacro SCAN_MENU "${SCAN_FILES}"
  !insertmacro SCAN_MENU "${SCAN_FOLDERS}"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro SCANNER_OFFLINE_REMOVE
  DeleteRegKey HKLM "${SCAN_FILES}"
  DeleteRegKey HKLM "${SCAN_FOLDERS}"
  ; An update runs the uninstaller too.
  ${If} $UpdateMode = 1
    !insertmacro HUETERD uninstall
  ${Else}
    ; "Start Hüter with Windows", if the person switched it on.
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "HueterHome"
    ; Copies made for Windows Sandbox. `rd` removes a link without following it,
    ; which matters because this runs as an administrator.
    SetShellVarContext current
    nsExec::Exec '"$SYSDIR\cmd.exe" /c rd /s /q "$LOCALAPPDATA\${BUNDLEID}\sandbox"'
    Pop $0
    ; Installers that updates downloaded.
    nsExec::Exec '"$SYSDIR\cmd.exe" /c rd /s /q "$LOCALAPPDATA\${BUNDLEID}\updates"'
    Pop $0
    SetShellVarContext all
    !insertmacro HUETERD remove
  ${EndIf}
!macroend
