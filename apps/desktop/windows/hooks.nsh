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

!macro NSIS_HOOK_PREINSTALL
  !insertmacro HUETERD uninstall
!macroend

!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec '"$INSTDIR\hueterd.exe" install'
  Pop $0
  DetailPrint "hueterd install: $0"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; An update runs the uninstaller too.
  ${If} $UpdateMode = 1
    !insertmacro HUETERD uninstall
  ${Else}
    !insertmacro HUETERD remove
  ${EndIf}
!macroend
