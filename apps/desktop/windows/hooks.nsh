; The installer's extra steps for the service, hueterd.
;
; It has to be stopped before its file can be replaced. If it can't be installed
; the app still works for everything that needs no administrator rights, and says
; that the service is missing.

; Hüter always goes here. The service only runs from Program Files, where other
; programs can't replace it, and the uninstaller and the right-click menu mustn't
; point anywhere less safe either. Written out, because the product's name isn't
; defined yet where the functions below are compiled.
!define HUETER_FOLDER "$PROGRAMFILES64\Hueter Home"

; Where an earlier install put Hüter, if that was outside Program Files.
Var HueterMovedFrom

; The folder page starts at that folder, even if an earlier install chose another,
; and its Next button is greyed out for any other.
!define MUI_CUSTOMFUNCTION_GUIINIT HueterStartFolder
!define MUI_DIRECTORYPAGE_TEXT_TOP "Hueter Home is installed in Program Files, where other programs can't change it. Its service doesn't run from anywhere else, so Next only works with the folder below."

Function HueterStartFolder
  StrCpy $INSTDIR "${HUETER_FOLDER}"
FunctionEnd

Function .onVerifyInstDir
  ${If} $INSTDIR != "${HUETER_FOLDER}"
    Abort
  ${EndIf}
FunctionEnd

; For the silent and the update modes, which show no folder page, and for a folder
; given with /D=. Runs before any file is written or any old program is run.
!macro USE_HUETER_FOLDER
  StrCpy $INSTDIR "${HUETER_FOLDER}"
  SetOutPath $INSTDIR
  StrCpy $HueterMovedFrom ""
  ReadRegStr $0 SHCTX "${UNINSTKEY}" "UninstallString"
  ${If} $0 != ""
    ; `"C:\a folder\uninstall.exe"`: without the quotes and the file's name.
    StrCpy $0 $0 -1 1
    ${GetParent} $0 $0
    GetFullPathName $0 $0
    StrLen $1 "$PROGRAMFILES64\"
    StrCpy $2 $0 $1
    ${If} $0 != ""
    ${AndIf} $2 != "$PROGRAMFILES64\"
      StrCpy $HueterMovedFrom $0
    ${EndIf}
  ${EndIf}
!macroend

; A copy that is running from a folder outside Program Files is closed: setup's
; own check only looks for one in the folder it installs into. It would stay on
; screen, and its files couldn't be deleted. Its children aren't ended with it,
; because after an update from the app setup is one of them.
!macro CLOSE_OLD_APP
  ${If} $HueterMovedFrom != ""
    nsExec::Exec '"$SYSDIR\taskkill.exe" /f /im huter-home.exe'
    Pop $0
    Sleep 1000
  ${EndIf}
!macroend

; The files of an install outside Program Files are taken away, and what pointed
; at them now points here. Only what Hüter installed is deleted, by name: the
; folder may be the person's own, with their files in it. A folder goes only if
; that leaves it empty, and a link instead of a folder is left alone. Nothing in
; there is run.
!macro DELETE_IN_OLD_FOLDER SUBFOLDER PATTERN
  ${GetFileAttributes} "$HueterMovedFrom\${SUBFOLDER}" "REPARSE_POINT" $0
  ${If} $0 != 1
    Delete "$HueterMovedFrom\${SUBFOLDER}\${PATTERN}"
    RMDir "$HueterMovedFrom\${SUBFOLDER}"
  ${EndIf}
!macroend

!macro LEAVE_OLD_FOLDER
  ${If} $HueterMovedFrom != ""
    Delete "$HueterMovedFrom\huter-home.exe"
    Delete "$HueterMovedFrom\hueterd.exe"
    Delete "$HueterMovedFrom\hu-scan-worker.exe"
    Delete "$HueterMovedFrom\huter-unlock.exe"
    Delete "$HueterMovedFrom\uninstall.exe"
    Delete "$HueterMovedFrom\Microsoft.Management.Deployment.winmd"
    !insertmacro DELETE_IN_OLD_FOLDER "threat-data" "rules.yar.z"
    !insertmacro DELETE_IN_OLD_FOLDER "threat-data" "hashes.txt.z"
    !insertmacro DELETE_IN_OLD_FOLDER "threat-data" "NOTICE.txt"
    !insertmacro DELETE_IN_OLD_FOLDER "threat-data" "version.txt"
    !insertmacro DELETE_IN_OLD_FOLDER "threat-data" "manifest.json"
    !insertmacro DELETE_IN_OLD_FOLDER "router" "hueter.pem"
    !insertmacro DELETE_IN_OLD_FOLDER "router" "hueter-agent-*.apk"
    ; An update leaves shortcuts alone, so they are pointed here.
    ${If} ${FileExists} "$SMPROGRAMS\${PRODUCTNAME}.lnk"
      CreateShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\huter-home.exe"
    ${EndIf}
    ${If} ${FileExists} "$DESKTOP\${PRODUCTNAME}.lnk"
      CreateShortcut "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\huter-home.exe"
    ${EndIf}
    ; "Start Hüter with Windows", if the person switched it on.
    ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "HueterHome"
    ${If} $0 != ""
      WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "HueterHome" '"$INSTDIR\huter-home.exe" --quiet'
    ${EndIf}
  ${EndIf}
!macroend

; Without its service Hüter can't change anything for the whole PC, so a failure
; is said, and a silent install ends with an error.
!macro HUETERD_INSTALL
  nsExec::ExecToStack '"$INSTDIR\hueterd.exe" install'
  Pop $0
  Pop $1
  DetailPrint "hueterd install: $0 $1"
  ${If} $0 != 0
    SetErrorLevel 2
    MessageBox MB_OK|MB_ICONEXCLAMATION "Hueter Home was copied, but Windows didn't start its service, so some things won't work. Restart the PC and run this setup again.$\n$\nWhat Windows said: $1" /SD IDOK
  ${EndIf}
!macroend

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
  !insertmacro USE_HUETER_FOLDER
  !insertmacro CLOSE_OLD_APP
  !insertmacro HUETERD uninstall
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro LEAVE_OLD_FOLDER
  !insertmacro HUETERD_INSTALL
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
