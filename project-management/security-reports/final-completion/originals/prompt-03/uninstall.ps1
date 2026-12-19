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

& $uninstaller /S
$code = $LASTEXITCODE
$after = (Test-Path -LiteralPath $userData -PathType Container)

if ($before -and -not $after) {
    Write-Error 'user data directory was removed by uninstall; this is a data-preservation defect'
    exit 3
}
if ($code -eq 0) {
    Write-Output "Application binaries removed. User data preserved at: $userData"
}
exit $code
