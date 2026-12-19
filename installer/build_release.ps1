<#
.SYNOPSIS
One authoritative ApplyMate installer build pipeline.

.DESCRIPTION
  qualification gate (qualify_payloads.py --check)
  -> canonical staging builder (build_payload.py)
  -> PowerShell 5.1 manifest verification (verify_payload.ps1)
  -> NSIS compilation of ApplyMate-Installer.nsi
  -> artifact verification

All release decisions live in the Python packaging modules. This script only
orchestrates them, locates tools, refuses output collisions and records results.

Modes:
  production - qualification must pass; artifact is a release candidate.
  test       - qualification blockers are reported but artifact is explicitly
               labelled -test and is NOT a production release.

Never overwrites an existing artifact or a non-empty staging directory.
#>
[CmdletBinding()]
param(
    [ValidateSet('production', 'test')][string]$Mode = 'production',
    [string]$Version = '1.0.1',
    [string]$SourceRoot = 'C:\xampp\htdocs\Laravel\ApplyMate',
    [string]$ReleaseDir,
    [string]$PythonExe = 'python',
    [string]$QualificationManifest,
    [string]$Makensis
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Step([string]$Text) { Write-Output "[build] $Text" }

if ([string]::IsNullOrWhiteSpace($ReleaseDir)) {
    $stamp = [DateTime]::UtcNow.ToString('yyyyMMdd-HHmmss') + '-' + [guid]::NewGuid().ToString('N').Substring(0, 8)
    $ReleaseDir = Join-Path $SourceRoot ("project-management\builds\prompt-06-" + $stamp)
}
$stagingRoot = Join-Path $ReleaseDir 'staging'
$staging = Join-Path $stagingRoot 'payload'
$artifacts = Join-Path $ReleaseDir 'artifacts'
$logs = Join-Path $ReleaseDir 'logs'
New-Item -ItemType Directory -Path $stagingRoot, $artifacts, $logs -Force | Out-Null

$suffix = if ($Mode -eq 'production') { '' } else { '-test' }
$out = Join-Path $artifacts "ApplyMate-Setup-$Version-Windows-x64$suffix.exe"
$nsisLog = Join-Path $logs "makensis-$Version$suffix.log"
$buildLog = Join-Path $logs "build-$Version$suffix.json"

if (-not [string]::IsNullOrWhiteSpace($QualificationManifest)) {
    $qualification = $QualificationManifest
} else {
    $qualification = Join-Path $SourceRoot 'installer\manifests\production-payload-qualification.json'
}
$packaging = Join-Path $SourceRoot 'installer\src\packaging'
$nsi = Join-Path $SourceRoot 'installer\src\ApplyMate-Installer.nsi'
$verifier = Join-Path $packaging 'verify_payload.ps1'

# --- 1. Production qualification (canonical gate) -------------------------
$qualifyScript = Join-Path $packaging 'qualify_payloads.py'
& $PythonExe $qualifyScript --check $qualification *> (Join-Path $logs 'qualification.json')
$qualifyExit = $LASTEXITCODE
Step "qualification_exit=$qualifyExit mode=$Mode"
Get-Content -LiteralPath (Join-Path $logs 'qualification.json') | ForEach-Object { Step $_ }
if ($Mode -eq 'production' -and $qualifyExit -ne 0) {
    Step 'ABORT: production qualification gate blocked; no staging created'
    exit 3
}

# --- 2. Canonical staging builder -----------------------------------------
$builder = Join-Path $packaging 'build_payload.py'
& $PythonExe $builder --source-root $SourceRoot --staging $staging --version $Version --mode $Mode --production-manifest $qualification *> $buildLog
$buildExit = $LASTEXITCODE
Step "build_exit=$buildExit staging=$staging"
Get-Content -LiteralPath $buildLog | ForEach-Object { Step $_ }
if ($buildExit -ne 0) { Step 'ABORT: canonical staging build failed'; exit 4 }

# --- 3. PowerShell 5.1 payload verification ------------------------------
& $verifier -InstallDir $staging *> (Join-Path $logs 'staging-verification.txt')
$verifyExit = $LASTEXITCODE
Step "staging_verification_exit=$verifyExit"
Get-Content -LiteralPath (Join-Path $logs 'staging-verification.txt') | ForEach-Object { Step $_ }
if ($verifyExit -ne 0) { Step 'ABORT: staged payload verification failed'; exit 5 }

# --- 4. NSIS tool discovery ----------------------------------------------
if ([string]::IsNullOrWhiteSpace($Makensis)) {
    $candidates = @(
        (Join-Path $SourceRoot 'tools\nsis\makensis.exe'),
        'C:\Program Files\NSIS\makensis.exe',
        'C:\Program Files (x86)\NSIS\makensis.exe'
    )
    $command = Get-Command makensis -ErrorAction SilentlyContinue
    if ($null -ne $command) { $candidates = @($command.Source) + $candidates }
    $Makensis = $candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
}
if ([string]::IsNullOrWhiteSpace($Makensis)) {
    Step 'BLOCKED: makensis not found; staging was built and verified but no installer was compiled'
    exit 6
}
Step "makensis=$Makensis"

if (Test-Path -LiteralPath $out) { Step "ABORT: output already exists: $out"; exit 7 }
if (-not (Test-Path -LiteralPath $nsi)) { Step "ABORT: NSIS entry point missing: $nsi"; exit 8 }

# --- 5. Compile the real release entry point ------------------------------
$include = Join-Path $staging 'installer\payload_files.nsh'
& $Makensis /V2 "/DPAYLOAD_DIR=$staging" "/DPAYLOAD_FILES=$include" "/DAPPVERSION=$Version" "/DOUTPUT=$out" $nsi *> $nsisLog
$nsisExit = $LASTEXITCODE
Step "nsis_exit=$nsisExit"
Get-Content -LiteralPath $nsisLog -Tail 8 | ForEach-Object { Step $_ }
if ($nsisExit -ne 0) { Step 'FAILED: NSIS compilation failed; installer not accepted'; exit 9 }

# --- 6. Artifact verification --------------------------------------------
if (-not (Test-Path -LiteralPath $out)) { Step 'FAILED: installer missing'; exit 10 }
$file = Get-Item -LiteralPath $out
$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $out).Hash.ToLowerInvariant()
Step "EXE_PATH=$($file.FullName)"
Step "EXE_BYTES=$($file.Length)"
Step "EXE_SHA256=$hash"
Step "MODE=$Mode"
Step 'EXIT_VERIFY=0'
exit 0
