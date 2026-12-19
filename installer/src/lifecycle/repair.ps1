param(
    [Parameter(Mandatory = $true)][string]$InstallRoot,
    [string]$InstallerPath,
    [switch]$Reinstall
)

$manifest = Join-Path $InstallRoot 'payload-manifest.json'
if (-not (Test-Path -LiteralPath $manifest -PathType Leaf)) {
    Write-Error "payload manifest missing: $manifest"
    exit 2
}

$verifier = Join-Path $InstallRoot 'installer\verify_payload.ps1'
if (-not (Test-Path -LiteralPath $verifier -PathType Leaf)) {
    Write-Error "payload verifier missing: $verifier"
    exit 2
}

& $verifier -InstallDir $InstallRoot
$code = $LASTEXITCODE
if ($code -eq 0) {
    Write-Output 'Repair check: all manifest files present and verified. No action required.'
    exit 0
}

Write-Output 'Repair check failed. Damaged or missing application components were reported above.'
Write-Output 'User data under %APPDATA%\ApplyMate is never modified by this script.'
if (-not $Reinstall) {
    Write-Output 'Read-only mode. Re-run with -Reinstall -InstallerPath <verified installer> to restore application files.'
    exit $code
}
if (-not $InstallerPath -or -not (Test-Path -LiteralPath $InstallerPath -PathType Leaf)) {
    Write-Error 'A verified installer path is required for -Reinstall.'
    exit 2
}
# Wait for the GUI installer before reporting completion.
$proc = Start-Process -FilePath $InstallerPath -ArgumentList @('/S', "/D=$InstallRoot") -Wait -PassThru
exit $proc.ExitCode
