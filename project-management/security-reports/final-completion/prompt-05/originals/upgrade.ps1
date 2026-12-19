param(
    [Parameter(Mandatory = $true)][string]$InstallRoot,
    [Parameter(Mandatory = $true)][string]$NewInstallerPath,
    [Parameter(Mandatory = $true)][string]$BackupRoot
)

if (-not (Test-Path -LiteralPath $NewInstallerPath -PathType Leaf)) {
    Write-Error "new installer not found: $NewInstallerPath"
    exit 2
}
if (-not (Test-Path -LiteralPath $InstallRoot -PathType Container)) {
    Write-Error "existing installation not found: $InstallRoot"
    exit 2
}

$backup = Join-Path $BackupRoot ('ApplyMate-pre-upgrade-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $backup -Force | Out-Null
$userData = Join-Path $env:APPDATA 'ApplyMate'
if (Test-Path -LiteralPath $userData -PathType Container) {
    Copy-Item -LiteralPath $userData -Destination (Join-Path $backup 'ApplyMate-userdata') -Recurse
}
Copy-Item -LiteralPath (Join-Path $InstallRoot 'payload-manifest.json') -Destination (Join-Path $backup 'payload-manifest.json')

# NSIS setup is a GUI executable: PowerShell's call operator does not wait for
# it. Start-Process -Wait guarantees extraction completes before verification.
$proc = Start-Process -FilePath $NewInstallerPath -ArgumentList @('/S', "/D=$InstallRoot") -Wait -PassThru
$code = $proc.ExitCode
if ($code -ne 0) {
    Write-Error "upgrade installer exited with code $code; application files may need rollback from $backup"
    exit $code
}

$verifier = Join-Path $InstallRoot 'installer\verify_payload.ps1'
if (Test-Path -LiteralPath $verifier -PathType Leaf) {
    & $verifier -InstallDir $InstallRoot
    exit $LASTEXITCODE
}
Write-Output "Upgrade completed; backup retained at $backup"
exit 0
