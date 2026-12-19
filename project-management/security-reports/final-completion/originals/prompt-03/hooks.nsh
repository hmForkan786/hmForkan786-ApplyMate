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
  ; %APPDATA%\ApplyMate is preserved by design.
  DetailPrint "Uninstalling ApplyMate application files only."
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  DetailPrint "User data, database, keys, backups and logs were preserved."
!macroend
