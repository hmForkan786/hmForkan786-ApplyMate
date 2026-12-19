; User-level test variant of ApplyMate installer (Phase 6.13C acceptance only)
; Phase 6.14 remediation: APPVERSION / OUTFILE / INSTALLDIR / PAYLOADDIR are
; overridable at compile time. Defaults preserve the original behaviour.

!define APPNAME "ApplyMate"

!ifndef APPVERSION
!define APPVERSION "1.0.1"
!endif

!define PUBLISHER "ApplyMate"

!ifndef PAYLOADDIR
!define PAYLOADDIR "C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Payload-Build\Run-20261126-Payload-03\staging"
!endif

!ifndef INSTALLDIR
!define INSTALLDIR "$LOCALAPPDATA\ApplyMate-Acceptance\Phase613Install-UserTest"
!endif

!ifndef OUTFILE
!define OUTFILE "ApplyMate-${APPVERSION}-Setup-UserTest.exe"
!endif

Name "${APPNAME} ${APPVERSION}"
OutFile "${OUTFILE}"
InstallDir "${INSTALLDIR}"
RequestExecutionLevel user
SetCompressor /SOLID lzma

Page directory
Page instfiles

UninstPage uninstConfirm
UninstPage instfiles

Section "Install Application and Runtime" SEC01
    SetOutPath "$INSTDIR"
    File /r "${PAYLOADDIR}\*.*"

    ; Version marker used by upgrade/rollback acceptance to identify the
    ; installed application version without touching user data.
    FileOpen $0 "$INSTDIR\version.txt" w
    FileWrite $0 "${APPVERSION}"
    FileClose $0

    WriteUninstaller "$INSTDIR\Uninstall.exe"
SectionEnd

Section "Uninstall"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir /r "$INSTDIR"
SectionEnd
