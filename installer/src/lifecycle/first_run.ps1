param(
    [Parameter(Mandatory = $true)][string]$InstallRoot,
    [string]$UserDataRoot = (Join-Path $env:APPDATA 'ApplyMate'),
    [string]$StateDir = (Join-Path $env:APPDATA 'ApplyMate\runtime-state'),
    [switch]$Execute
)

$helper = Join-Path $InstallRoot 'ApplyMate.RuntimeManager.exe'
if (-not (Test-Path -LiteralPath $helper -PathType Leaf)) {
    Write-Error "Runtime Manager executable not found: $helper"
    exit 2
}

$argsList = @(
    'first-run-complete',
    '--install-root', $InstallRoot,
    '--user-data-root', $UserDataRoot,
    '--state-dir', $StateDir
)
if ($Execute) { $argsList += '--execute' } else { Write-Output 'Preflight only; pass -Execute to authorize mutation.' }

$proc = Start-Process -FilePath $helper -ArgumentList $argsList -Wait -NoNewWindow -PassThru
Write-Output "first-run-complete exit code: $($proc.ExitCode)"
exit $proc.ExitCode
