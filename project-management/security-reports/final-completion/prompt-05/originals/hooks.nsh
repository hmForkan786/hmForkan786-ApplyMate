; ApplyMate NSIS hooks. No wildcard file inclusion and no automatic runtime start.
!macro NSIS_HOOK_PREINSTALL
  ; The generated payload list is resolved at compile time by !include.
  ; No build-machine path is ever checked on the target machine.
  DetailPrint "Installing verified offline payload."
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; D-12: runtime start remains explicit. Provisioning occurs on first launch
  ; through the existing Tauri shell -> Runtime Manager first-run-complete flow.
  DetailPrint "ApplyMate files installed. First launch completes first-run provisioning."
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Uninstall never terminates processes by name or port. User data under
  ; %APPDATA%\ApplyMate is outside the cleanup scope (per-user install root only).
  DetailPrint "Uninstalling ApplyMate application files only."
!macroend

; RESULT is the cleanup exit code from uninstall_cleanup.ps1.
; Never claim success unless the cleanup actually completed.
!macro NSIS_HOOK_POSTUNINSTALL RESULT
  ${If} ${RESULT} == "0"
    DetailPrint "Uninstall complete. User data under %APPDATA%\ApplyMate was not touched and remains preserved."
  ${Else}
    DetailPrint "Uninstall did not fully complete (cleanup code ${RESULT}). User data under %APPDATA%\ApplyMate was not touched."
  ${EndIf}
!macroend
