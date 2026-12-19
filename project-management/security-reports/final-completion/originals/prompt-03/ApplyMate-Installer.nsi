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
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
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
  ; Extended-length, bounded removal of the exact program root only.
  ; User data lives outside $INSTDIR and is never touched.
  nsExec::ExecToStack '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$INSTDIR\installer\uninstall_cleanup.ps1" -InstallRoot "$INSTDIR"'
  Pop $0
  Pop $1
  ${If} $0 != "0"
    DetailPrint $1
    DetailPrint "WARNING: program directory was not fully removed."
  ${EndIf}
  !insertmacro NSIS_HOOK_POSTUNINSTALL
SectionEnd
