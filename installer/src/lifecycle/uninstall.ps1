param(
    [Parameter(Mandatory = $true)][string]$InstallRoot
)

$uninstaller = Join-Path $InstallRoot 'Uninstall.exe'
if (-not (Test-Path -LiteralPath $uninstaller -PathType Leaf)) {
    Write-Error "uninstaller not found: $uninstaller"
    exit 2
}

$userData = Join-Path $env:APPDATA 'ApplyMate'
$before = (Test-Path -LiteralPath $userData -PathType Container)

# NSIS is a GUI executable: the call operator does not wait for it.
# Start-Process -Wait guarantees the user-data check runs after completion.
$proc = Start-Process -FilePath $uninstaller -ArgumentList @('/S') -Wait -PassThru
$code = $proc.ExitCode
$after = (Test-Path -LiteralPath $userData -PathType Container)

if ($before -and -not $after) {
    Write-Error 'user data directory was removed by uninstall; this is a data-preservation defect'
    exit 3
}
if ($code -ne 0) {
    exit $code
}
# The NSIS uninstaller process always exits 0 (stub limitation proven by
# micro-probes; the installer stub honours SetErrorLevel, the uninstaller
# stub does not). A remaining install root therefore means cleanup was
# refused or partial: classify it with the cleanup plan and report the
# real code instead of claiming success.
if (Test-Path -LiteralPath $InstallRoot -PathType Container) {
    $cleanupScript = Join-Path $PSScriptRoot 'uninstall_cleanup.ps1'
    if (Test-Path -LiteralPath $cleanupScript -PathType Leaf) {
        & powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $cleanupScript -InstallRoot $InstallRoot -PlanOnly | Out-Null
        if ($LASTEXITCODE -ne 0) {
            Write-Error "uninstall cleanup refused (code $LASTEXITCODE); application files preserved for retry"
            exit $LASTEXITCODE
        }
    }
    Write-Error 'uninstall cleanup did not complete; installation root remains'
    exit 5
}
Write-Output "Application binaries removed. User data preserved at: $userData"
exit 0
