; ApplyMate Windows Installer
; Technology: NSIS 3.13
; Payload source: staged production runtime payload.
; This installer copies files only; it does not provision the database,
; run migrations, or start services. First-run setup is completed by
; ApplyMate Runtime Manager after installation.

!define APPNAME "ApplyMate"

!ifndef APPVERSION
!define APPVERSION "1.0.1"
!endif

!define PUBLISHER "ApplyMate"

!ifndef PAYLOADDIR
!error "PAYLOADDIR must be provided (/DPAYLOADDIR=<staged-payload>)"
!endif

!ifndef INSTALLDIR
!define INSTALLDIR "$PROGRAMFILES64\ApplyMate"
!endif

!ifndef OUTFILE
!define OUTFILE "ApplyMate-${APPVERSION}-Setup.exe"
!endif

Name "${APPNAME} ${APPVERSION}"
OutFile "${OUTFILE}"
InstallDir "${INSTALLDIR}"
RequestExecutionLevel admin
SetCompressor /SOLID lzma

!include "MUI2.nsh"

!define MUI_FINISHPAGE_TEXT "ApplyMate files have been installed.$\r$\n$\r$\nFirst-run setup is still required before use. Launch ApplyMate and run first-run setup to provision the managed database, apply migrations, and start runtime services."
!define MUI_FINISHPAGE_RUN "$INSTDIR\ApplyMate.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch ApplyMate to complete first-run setup"
!define MUI_FINISHPAGE_RUN_PARAMETERS ""

!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "Install Application and Runtime" SEC01
    SetOutPath "$INSTDIR"
    File /r "${PAYLOADDIR}\*.*"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
SectionEnd

Section "Uninstall"
    ; Remove install tree only. User data in %APPDATA%\ApplyMate is preserved
    ; by this installer and must not be deleted here.
    Delete "$INSTDIR\Uninstall.exe"
    RMDir /r "$INSTDIR"
SectionEnd
