; The installer's extra steps for the service, hueterd.
;
; It has to be stopped before its file can be replaced. If it can't be installed
; the app still works for everything that needs no administrator rights, and says
; that the service is missing.

!macro HUETERD_REMOVE
  IfFileExists "$INSTDIR\hueterd.exe" 0 +3
    nsExec::Exec '"$INSTDIR\hueterd.exe" uninstall'
    Pop $0
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro HUETERD_REMOVE
!macroend

!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec '"$INSTDIR\hueterd.exe" install'
  Pop $0
  DetailPrint "hueterd install: $0"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro HUETERD_REMOVE
!macroend
