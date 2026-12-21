; ApplyMate Windows installer — clean NSIS implementation using explicit payload inclusion.
; Generated payload list is produced by installer/src/packaging/build_payload.py.
; Explicit generated file list only; no recursive wildcard, no Inno Setup dependency.
;
; Upgrade transaction (Prompt 05):
;   .onInit refuses custom install directories.
;   Install section calls upgrade-transaction.ps1 Prepare, installs the new
;   payload into a sibling staging directory, verifies it there, then calls
;   Commit which activates it via a same-volume rename. .onInstFailed calls
;   Rollback; .onInstSuccess calls Confirm. Rollback data is never deleted.

!ifndef APPVERSION
  !define APPVERSION "1.0.1"
!endif
!ifndef PAYLOAD_DIR
  !error "PAYLOAD_DIR must be supplied: makensis /DPAYLOAD_DIR=<staging> ApplyMate-Installer.nsi"
!endif
!ifndef PAYLOAD_FILES
  !define PAYLOAD_FILES "${PAYLOAD_DIR}\installer\payload_files.nsh"
!endif
!ifndef OUTPUT
  !define OUTPUT "ApplyMate-Setup-${APPVERSION}-Windows-x64.exe"
!endif
!ifndef INSTALLDIR
  !define INSTALLDIR "$LOCALAPPDATA\Programs\ApplyMate"
!endif

!define MUI_ICON "applymate.ico"
!define MUI_UNICON "applymate.ico"
!define MUI_WELCOMEPAGE_TITLE "Welcome to ApplyMate Desktop"
!define MUI_WELCOMEPAGE_TEXT "This wizard will install ApplyMate Desktop, your AI personal job assistant, completely offline.$\r$\n$\r$\nNo Internet connection is required during installation."
Icon "applymate.ico"
UninstallIcon "applymate.ico"

Name "ApplyMate Desktop ${APPVERSION}"
OutFile "${OUTPUT}"
InstallDir "${INSTALLDIR}"
RequestExecutionLevel user
SetCompressor /SOLID lzma
SetCompressorDictSize 32
ShowInstDetails show

!define APPVERSION4 "${APPVERSION}.0"
VIProductVersion "${APPVERSION4}"
VIAddVersionKey "CompanyName" "ApplyMate"
VIAddVersionKey "FileDescription" "ApplyMate Desktop - Final Release Installer"
VIAddVersionKey "ProductName" "ApplyMate Desktop"
VIAddVersionKey "FileVersion" "${APPVERSION4}"
VIAddVersionKey "ProductVersion" "${APPVERSION4}"

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "hooks.nsh"

!define MUI_ABORTWARNING
; E-6 policy: the per-user install root is fixed. No directory page is offered.
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Var UpgradeRoot
Var UpgradeStaging
Var UpgradeExit
Var UpgradeOutput

Function .onInit
  StrCpy $UpgradeRoot "$LOCALAPPDATA\Programs\ApplyMate"
  ; /D=custom is not supported: the cleanup and transaction roots are exact.
  StrCpy $0 $INSTDIR
  ${If} $0 != $UpgradeRoot
    MessageBox MB_ICONSTOP "ApplyMate only supports the per-user install directory: $UpgradeRoot"
    Abort
  ${EndIf}
  ; Extract the trusted transaction helper from this installer so a fresh
  ; installation works before any program files exist on the target machine.
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File "/oname=upgrade-transaction.ps1" "${PAYLOAD_DIR}\installer\upgrade-transaction.ps1"
FunctionEnd

Function .onInstFailed
  ; Backstop rollback (idempotent). Section-level failures call
  ; RollbackAndVerify synchronously before Abort; this callback covers any
  ; remaining abort path, including NSIS file-write aborts.
  nsExec::ExecToStack '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\upgrade-transaction.ps1" -Action Rollback'
  Pop $UpgradeExit
  Pop $UpgradeOutput
  DetailPrint $UpgradeOutput
  ${If} $UpgradeExit != "0"
    DetailPrint "WARNING: rollback did not complete. See %APPDATA%\ApplyMate\runtime-state\upgrade-transaction.json"
  ${EndIf}
  ${IfNot} ${FileExists} "$UpgradeRoot\version.txt"
    DetailPrint "WARNING: previous installation root not found after rollback. Recovery material was preserved."
  ${EndIf}
FunctionEnd

Function RollbackAndVerify
  ; Synchronous rollback for post-Prepare section failures. Runs the
  ; transaction Rollback action, checks its exit code, and confirms the
  ; previous installation root was actually restored before the caller
  ; aborts the install. Never reports success on an unconfirmed rollback.
  nsExec::ExecToStack '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\upgrade-transaction.ps1" -Action Rollback'
  Pop $UpgradeExit
  Pop $UpgradeOutput
  DetailPrint $UpgradeOutput
  ${If} $UpgradeExit != "0"
    MessageBox MB_ICONSTOP "Rollback failed (exit code $UpgradeExit). The previous installation and recovery material were preserved; see $APPDATA\ApplyMate\runtime-state\upgrade-transaction.json"
    Return
  ${EndIf}
  IfFileExists "$UpgradeRoot\version.txt" rollback_verified rollback_unconfirmed
  rollback_verified:
    DetailPrint "Rollback confirmed: previous installation restored."
    Return
  rollback_unconfirmed:
    MessageBox MB_ICONSTOP "Rollback did not restore the previous installation. Recovery material was preserved; see $APPDATA\ApplyMate\runtime-state\upgrade-transaction.json"
FunctionEnd

Function .onInstSuccess
  ; Confirm marks the transaction observed as successful. Rollback data is retained.
  nsExec::ExecToStack '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\upgrade-transaction.ps1" -Action Confirm'
  Pop $UpgradeExit
  Pop $UpgradeOutput
  DetailPrint $UpgradeOutput
FunctionEnd

Section "Install ApplyMate" SEC_INSTALL
  !insertmacro NSIS_HOOK_PREINSTALL

  ; --- Transaction prepare: verify old install, stop runtime, preserve it ---
  ; Move NSIS's own working directory out of the install/staging trees so the
  ; transaction can rename them on the same volume.
  SetOutPath "$PLUGINSDIR"
  nsExec::ExecToStack '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\upgrade-transaction.ps1" -Action Prepare -InstallRoot "$UpgradeRoot" -PythonExe "$UpgradeRoot\runtime\python\python.exe" -SkipOldPayloadVerification'
  Pop $UpgradeExit
  Pop $UpgradeOutput
  ${If} $UpgradeExit != "0"
    DetailPrint $UpgradeOutput
    IfSilent preflight_failed_silent
      MessageBox MB_ICONSTOP "Upgrade preflight failed. No files were changed.$\r$\n$\r$\n$UpgradeOutput"
    preflight_failed_silent:
    SetErrorLevel 2
    Abort
  ${EndIf}
  ; Derive the staging path from the approved root. Prepare's stdout also
  ; carries verifier and orchestrator diagnostics on upgrades, so it must
  ; never be used as a filesystem path (multi-line output corrupted
  ; $INSTDIR and broke the first payload write).
  StrLen $R0 $UpgradeRoot
  IntOp $R0 $R0 - 9
  StrCpy $UpgradeStaging $UpgradeRoot $R0
  StrCpy $UpgradeStaging "$UpgradeStagingApplyMate.staging"
  StrCpy $INSTDIR $UpgradeStaging

  ; --- Install into the isolated staging directory ---
  SetOutPath "$INSTDIR"
  CreateDirectory "$INSTDIR\installer"
  CreateDirectory "$INSTDIR\app"
  CreateDirectory "$INSTDIR\runtime"

  !include "${PAYLOAD_FILES}"

  ; Verify the staged payload before activation.
  IfFileExists "$INSTDIR\payload-manifest.json" 0 staging_manifest_missing
  nsExec::ExecToStack '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$INSTDIR\installer\verify_payload.ps1" -InstallDir "$INSTDIR"'
  Pop $UpgradeExit
  Pop $UpgradeOutput
  ${If} $UpgradeExit != "0"
    DetailPrint $UpgradeOutput
    IfSilent staging_verify_failed_silent
      MessageBox MB_ICONSTOP "Payload integrity verification failed. Installation aborted."
    staging_verify_failed_silent:
    Call RollbackAndVerify
    SetErrorLevel 2
    Abort
  ${EndIf}
  Goto staging_manifest_ok
  staging_manifest_missing:
    IfSilent staging_manifest_missing_silent
      MessageBox MB_ICONSTOP "Payload manifest is missing. Installation aborted."
    staging_manifest_missing_silent:
    Call RollbackAndVerify
    SetErrorLevel 2
    Abort
  staging_manifest_ok:

  ; --- Commit: activate the verified staging tree ---
  SetOutPath "$PLUGINSDIR"
  nsExec::ExecToStack '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\upgrade-transaction.ps1" -Action Commit -InstallRoot "$UpgradeRoot" -StagingDir "$UpgradeStaging"'
  Pop $UpgradeExit
  Pop $UpgradeOutput
  ${If} $UpgradeExit != "0"
    DetailPrint $UpgradeOutput
    IfSilent activation_failed_silent
      MessageBox MB_ICONSTOP "Activation failed. The previous installation will be restored."
    activation_failed_silent:
    Call RollbackAndVerify
    SetErrorLevel 2
    Abort
  ${EndIf}

  StrCpy $INSTDIR $UpgradeRoot
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  !ifndef NO_SHORTCUTS
    CreateDirectory "$SMPROGRAMS\ApplyMate Desktop"
    CreateShortCut "$SMPROGRAMS\ApplyMate Desktop\ApplyMate Desktop.lnk" "$INSTDIR\ApplyMate.cmd" "" "$INSTDIR\ApplyMate.ico" 0
    CreateShortCut "$SMPROGRAMS\ApplyMate Desktop\Uninstall ApplyMate Desktop.lnk" "$INSTDIR\Uninstall.exe" "" "$INSTDIR\ApplyMate.ico" 0
    CreateShortCut "$DESKTOP\ApplyMate Desktop.lnk" "$INSTDIR\ApplyMate.cmd" "" "$INSTDIR\ApplyMate.ico" 0
  !endif

  !insertmacro NSIS_HOOK_POSTINSTALL
SectionEnd

Section "Uninstall" SEC_UNINSTALL
  !insertmacro NSIS_HOOK_PREUNINSTALL
  ; Run the bounded cleanup first, from NSIS's private temp directory so the
  ; script never deletes itself while executing. Shortcuts and the
  ; uninstaller itself are removed only after cleanup succeeds, so a refused
  ; cleanup preserves retry capability. The cleanup exit code is propagated
  ; as the uninstaller process exit code via SetErrorLevel.
  StrCpy $R0 "4"
  StrCpy $R1 "cleanup script unavailable; application files were left in place"
  InitPluginsDir
  IfFileExists "$INSTDIR\installer\uninstall_cleanup.ps1" 0 cleanup_source_missing
    CopyFiles /SILENT "$INSTDIR\installer\uninstall_cleanup.ps1" "$PLUGINSDIR\uninstall_cleanup.ps1"
    IfFileExists "$PLUGINSDIR\uninstall_cleanup.ps1" 0 cleanup_source_missing
      nsExec::ExecToStack '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\uninstall_cleanup.ps1" -InstallRoot "$INSTDIR" -Fast'
      Pop $R0
      Pop $R1
      Goto cleanup_ran
  cleanup_source_missing:
    StrCpy $R0 "4"
    StrCpy $R1 "cleanup script unavailable; application files were left in place"
  cleanup_ran:
  DetailPrint $R1
  ${If} $R0 == "0"
    DetailPrint "Application files removed."
    !ifndef NO_SHORTCUTS
      Delete "$SMPROGRAMS\ApplyMate Desktop\ApplyMate Desktop.lnk"
      Delete "$SMPROGRAMS\ApplyMate Desktop\Uninstall ApplyMate Desktop.lnk"
      Delete "$DESKTOP\ApplyMate Desktop.lnk"
      RMDir "$SMPROGRAMS\ApplyMate Desktop"
    !endif
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
  ${Else}
    ${If} $R0 == "2"
      DetailPrint "Cleanup refused: ApplyMate is still running or could not be stopped. Files were preserved."
    ${ElseIf} $R0 == "3"
      DetailPrint "Cleanup refused: install directory is not the approved ApplyMate root."
    ${ElseIf} $R0 == "4"
      DetailPrint "Cleanup refused: payload inventory could not be reconciled. Files were preserved."
    ${Else}
      DetailPrint "Partial cleanup: some application files or directories could not be removed."
    ${EndIf}
    IfSilent cleanup_failed_silent
      ${If} $R0 == "2"
        MessageBox MB_ICONSTOP "ApplyMate is still running or could not be stopped. Quit ApplyMate and run the uninstaller again. Application files, shortcuts and the uninstaller were preserved."
      ${Else}
        MessageBox MB_ICONSTOP "Uninstall cleanup failed (code $R0). Application files, shortcuts and the uninstaller were preserved; resolve the cause and retry."
      ${EndIf}
    cleanup_failed_silent:
    SetErrorLevel $R0
  ${EndIf}
  !insertmacro NSIS_HOOK_POSTUNINSTALL $R0
SectionEnd
