<#
.SYNOPSIS
Compatibility wrapper for upgrades. The real transaction is owned by the NSIS
installer (see ApplyMate-Installer.nsi and upgrade-transaction.ps1).

.DESCRIPTION
This wrapper never copies or deletes installation files itself. It refuses to
launch a new installer while an earlier transaction is incomplete, and it
confirms a committed transaction after the installer completes. BackupRoot is
retained for command-line compatibility but is intentionally unused: rollback
material is the sibling ApplyMate.rollback directory owned by the transaction.
#>
param(
    [Parameter(Mandatory = $true)][string]$InstallRoot,
    [Parameter(Mandatory = $true)][string]$NewInstallerPath,
    [string]$BackupRoot,
    [string]$PythonExe
)

$ErrorActionPreference = 'Stop'
$helper = Join-Path $PSScriptRoot 'upgrade-transaction.ps1'
if (-not (Test-Path -LiteralPath $helper -PathType Leaf)) {
    Write-Error "transaction helper not found: $helper"
    exit 2
}
& $helper -Action Status
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$status = & $helper -Action Status | Out-String
if ($status -match '"state":"(DETECTED|PREFLIGHT_PASSED|BACKUP_CREATED|STAGING_READY|PAYLOAD_VERIFIED|ACTIVATION_STARTED|ACTIVATED|ROLLBACK_STARTED|ROLLBACK_FAILED)"') {
    Write-Output 'Incomplete upgrade transaction detected. Run upgrade-transaction.ps1 -Action Rollback before upgrading again.'
    exit 2
}

if (-not (Test-Path -LiteralPath $NewInstallerPath -PathType Leaf)) {
    Write-Error "new installer not found: $NewInstallerPath"
    exit 2
}
$proc = Start-Process -FilePath $NewInstallerPath -ArgumentList @('/S') -Wait -PassThru
$code = $proc.ExitCode
if ($code -ne 0) {
    Write-Error "installer exited with code $code; rollback is handled by the installer"
    exit $code
}
& $helper -Action Confirm
exit $LASTEXITCODE
