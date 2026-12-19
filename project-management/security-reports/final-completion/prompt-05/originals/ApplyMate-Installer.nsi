; ApplyMate Windows installer — clean NSIS implementation using explicit payload inclusion.
; Generated payload list is produced by installer/src/packaging/build_payload.py.
; Explicit generated file list only; no recursive wildcard, no Inno Setup dependency, no automatic runtime start.

!ifndef APPVERSION
  !define APPVERSION "0.1.0"
!endif
!ifndef PAYLOAD_DIR
  !error "PAYLOAD_DIR must be supplied: makensis /DPAYLOAD_DIR=<staging> ApplyMate-Installer.nsi"
!endif
!ifndef PAYLOAD_FILES
  !define PAYLOAD_FILES "${PAYLOAD_DIR}\installer\payload_files.nsh"
!endif
!ifndef OUTPUT
  !define OUTPUT "ApplyMate-${APPVERSION}-Setup.exe"
!endif
!ifndef INSTALLDIR
  !define INSTALLDIR "$LOCALAPPDATA\Programs\ApplyMate"
!endif

!define MUI_ICON "applymate.ico"
!define MUI_UNICON "applymate.ico"
!define MUI_WELCOMEPAGE_TITLE "Welcome to ApplyMate"
!define MUI_WELCOMEPAGE_TEXT "This wizard will install ApplyMate, your AI personal job assistant, completely offline.$\r$\n$\r$\nNo Internet connection is required during installation."
Icon "applymate.ico"
UninstallIcon "applymate.ico"

Name "ApplyMate ${APPVERSION}"
OutFile "${OUTPUT}"
InstallDir "${INSTALLDIR}"
RequestExecutionLevel user
SetCompressor /SOLID lzma
SetCompressorDictSize 32
ShowInstDetails show

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "hooks.nsh"

!define MUI_ABORTWARNING
; E-6 policy: the per-user install root is fixed ($LOCALAPPDATA\Programs\ApplyMate).
; No directory page is offered because cleanup only accepts that exact root.
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "Install ApplyMate" SEC_INSTALL
  !insertmacro NSIS_HOOK_PREINSTALL

  SetOutPath "$INSTDIR"
  CreateDirectory "$INSTDIR\installer"
  CreateDirectory "$INSTDIR\app"
  CreateDirectory "$INSTDIR\runtime"

  ; Explicit, generated file list — fail closed if missing.
  !include "${PAYLOAD_FILES}"

  ; Install-time integrity gate. The manifest is itself packaged, so this
  ; verifies the bytes actually written on the target machine.
  IfFileExists "$INSTDIR\payload-manifest.json" 0 manifest_missing
  nsExec::ExecToStack '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$INSTDIR\installer\verify_payload.ps1" -InstallDir "$INSTDIR"'
  Pop $0
  Pop $1
  ${If} $0 != "0"
    DetailPrint $1
    MessageBox MB_ICONSTOP "Payload integrity verification failed. Installation aborted."
    Abort
  ${EndIf}
  Goto manifest_ok
  manifest_missing:
    MessageBox MB_ICONSTOP "Payload manifest is missing. Installation aborted."
    Abort
  manifest_ok:

  WriteUninstaller "$INSTDIR\Uninstall.exe"

  !ifndef NO_SHORTCUTS
    CreateDirectory "$SMPROGRAMS\ApplyMate"
    CreateShortCut "$SMPROGRAMS\ApplyMate\ApplyMate.lnk" "$INSTDIR\ApplyMate.cmd" "" "$INSTDIR\ApplyMate.ico" 0
    CreateShortCut "$SMPROGRAMS\ApplyMate\Uninstall ApplyMate.lnk" "$INSTDIR\Uninstall.exe" "" "$INSTDIR\ApplyMate.ico" 0
    CreateShortCut "$DESKTOP\ApplyMate.lnk" "$INSTDIR\ApplyMate.cmd" "" "$INSTDIR\ApplyMate.ico" 0
  !endif

  !insertmacro NSIS_HOOK_POSTINSTALL
SectionEnd

Section "Uninstall" SEC_UNINSTALL
  !insertmacro NSIS_HOOK_PREUNINSTALL
  !ifndef NO_SHORTCUTS
    Delete "$SMPROGRAMS\ApplyMate\ApplyMate.lnk"
    Delete "$SMPROGRAMS\ApplyMate\Uninstall ApplyMate.lnk"
    Delete "$DESKTOP\ApplyMate.lnk"
    RMDir "$SMPROGRAMS\ApplyMate"
  !endif
  Delete "$INSTDIR\Uninstall.exe"
  ; E-7: run the bounded cleanup from NSIS's private temp directory so the
  ; script never deletes itself while executing. $PLUGINSDIR is created and
  ; removed by NSIS for this uninstaller instance.
  StrCpy $R0 "4"
  StrCpy $R1 "cleanup script unavailable; application files were left in place"
  InitPluginsDir
  IfFileExists "$INSTDIR\installer\uninstall_cleanup.ps1" 0 cleanup_source_missing
    CopyFiles /SILENT "$INSTDIR\installer\uninstall_cleanup.ps1" "$PLUGINSDIR\uninstall_cleanup.ps1"
    IfFileExists "$PLUGINSDIR\uninstall_cleanup.ps1" 0 cleanup_source_missing
      nsExec::ExecToStack '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\uninstall_cleanup.ps1" -InstallRoot "$INSTDIR"'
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
  ${ElseIf} $R0 == "3"
    DetailPrint "Cleanup refused: install directory is not the approved ApplyMate root."
  ${ElseIf} $R0 == "4"
    DetailPrint "Cleanup refused: payload inventory could not be reconciled. Files were preserved."
  ${Else}
    DetailPrint "Partial cleanup: some application files or directories could not be removed."
  ${EndIf}
  ; E-8: status is conditional on the actual cleanup result.
  !insertmacro NSIS_HOOK_POSTUNINSTALL $R0
SectionEnd
