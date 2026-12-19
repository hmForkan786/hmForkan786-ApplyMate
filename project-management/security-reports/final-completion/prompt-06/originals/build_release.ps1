<#
.SYNOPSIS
Guarded ApplyMate unsigned-RC build: validate, gate, compile, verify.

.DESCRIPTION
1. Restage the branded frontend/branding and launcher files.
2. Run payload validation and regenerate the manifest/NSIS include.
3. Capture the Python exit code immediately and stop on failure.
4. Run NSIS only when every gate passes.
5. Check the NSIS exit code separately, verify the EXE path/size/SHA-256,
   the branded bundle in the staged output, and launcher files in the manifest.

Never overwrites previous installers: the output name is versioned.
#>
[CmdletBinding()]
param(
    [string]$Version = '0.1.0-p8-6-rc2',
    [string]$ReleaseDir = 'C:\xampp\htdocs\Laravel\ApplyMate\project-management\builds\P8-2-Desktop-UI-0.1.0-p8-2-rc1'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$repo = 'C:\xampp\htdocs\Laravel\ApplyMate'
$staging = Join-Path $ReleaseDir 'staging'
$superseded = Join-Path $ReleaseDir 'superseded'
$artifacts = Join-Path $ReleaseDir 'artifacts'
$logs = Join-Path $ReleaseDir 'logs'
New-Item -ItemType Directory -Path $superseded, $artifacts, $logs -Force | Out-Null
$out = Join-Path $artifacts "ApplyMate-Setup-$Version-unsigned.exe"
$nsisLog = Join-Path $logs "makensis-$Version.log"

function Step([string]$Text) { Write-Output "[build] $Text" }

# --- 1. Restage -----------------------------------------------------------
if (Test-Path "$staging\app\backend\public\build") {
    $preserve = Join-Path $superseded ("public-build-" + $Version)
    if (-not (Test-Path $preserve)) { Move-Item -LiteralPath "$staging\app\backend\public\build" -Destination $preserve }
}
robocopy "$repo\backend\public\build" "$staging\app\backend\public\build" /E /NFL /NDL /NJH /NJS /NP | Out-Null
robocopy "$repo\backend\public\branding" "$staging\app\backend\public\branding" /E /NFL /NDL /NJH /NJS /NP | Out-Null
Copy-Item "$repo\installer\src\applymate-launch.cmd" "$staging\ApplyMate.cmd" -Force
Copy-Item "$repo\installer\src\applymate-launch.ps1" "$staging\ApplyMate-launch.ps1" -Force
Copy-Item "$repo\worker\runtime_orchestrator.py" "$staging\app\worker\runtime_orchestrator.py" -Force
Copy-Item "$repo\backend\resources\views\app.blade.php" "$staging\app\backend\resources\views\app.blade.php" -Force
Copy-Item "$repo\installer\src\lifecycle\upgrade-transaction.ps1" "$staging\installer\upgrade-transaction.ps1" -Force
Set-Content -LiteralPath "$staging\version.txt" -Value $Version -Encoding ASCII

# --- 2. Validate + regenerate ---------------------------------------------
$validator = @'
import json, sys
from pathlib import Path
sys.path.insert(0, r'C:\xampp\htdocs\Laravel\ApplyMate\installer\src\packaging')
from allowlist import validate_staging
from payload_manifest import generate, write, render_nsis_include
root = Path(sys.argv[1])
version = sys.argv[2]
v = validate_staging(root)
if v['ok']:
    (root / 'installer' / 'payload_files.nsh').write_text(render_nsis_include(v['accepted']), encoding='utf-8')
    m = generate(root, version, [p for p in v['accepted'] if p != 'payload-manifest.json'])
    write(root, m)
    print(json.dumps({'ok': True, 'violations': [], 'packaged': len(v['accepted']),
                      'hashed': m['file_count'], 'aggregate_sha256': m['aggregate_sha256']}))
else:
    print(json.dumps({'ok': False, 'violations': v['violations'][:10], 'packaged': len(v['accepted'])}))
'@
$validationOutput = $validator | & python - $staging $Version
$pythonExit = $LASTEXITCODE   # captured immediately
Step "python_exit=$pythonExit"
$validationOutput | ForEach-Object { Step $_ }
if ($pythonExit -ne 0) { Step 'ABORT: validation process failed'; exit 10 }
$validation = $validationOutput | ConvertFrom-Json
if (-not $validation.ok) { Step 'ABORT: allowlist validation failed'; exit 11 }
if (@($validation.violations).Count -ne 0) { Step 'ABORT: violations present'; exit 12 }
if (-not (Test-Path "$staging\installer\payload_files.nsh")) { Step 'ABORT: payload_files.nsh missing'; exit 13 }
if (-not (Test-Path "$staging\payload-manifest.json")) { Step 'ABORT: payload manifest missing'; exit 14 }

# --- 3. Branding + launcher gates on the staged bundle --------------------
$brandHits = Select-String -Path "$staging\app\backend\public\build\assets\*.js" -Pattern 'am-bg' -List -ErrorAction SilentlyContinue
$brandInBuild = [bool]$brandHits
Step "BRAND_COMPONENT_IN_BUILD=$brandInBuild"
if (-not $brandInBuild) { Step 'ABORT: staged bundle is not branded'; exit 15 }
$manifest = Get-Content "$staging\payload-manifest.json" -Raw | ConvertFrom-Json
$manifestPaths = @($manifest.files | ForEach-Object { $_.path })
foreach ($required in @('ApplyMate-launch.ps1', 'app/worker/runtime_orchestrator.py', 'ApplyMate.cmd', 'ApplyMate.ico')) {
    $present = $manifestPaths -contains $required
    Step "MANIFEST_CONTAINS_${required}=$present"
    if (-not $present) { Step "ABORT: $required missing from manifest"; exit 16 }
}

# --- 4. NSIS (separate exit code) -----------------------------------------
if (Test-Path -LiteralPath $out) { Step "ABORT: output already exists: $out"; exit 17 }
& "${env:ProgramFiles(x86)}\NSIS\makensis.exe" /V2 "/DPAYLOAD_DIR=$staging" "/DPAYLOAD_FILES=$staging\installer\payload_files.nsh" "/DAPPVERSION=$Version" "/DOUTPUT=$out" "$repo\installer\src\ApplyMate-Installer.nsi" *> $nsisLog
$nsisExit = $LASTEXITCODE
Step "nsis_exit=$nsisExit"
Get-Content -LiteralPath $nsisLog -Tail 5 | ForEach-Object { Step $_ }
if ($nsisExit -ne 0) { Step 'FAILED: NSIS compilation failed; installer not accepted'; exit 20 }

# --- 5. Verify the artifact -------------------------------------------------
if (-not (Test-Path -LiteralPath $out)) { Step 'FAILED: installer missing'; exit 21 }
$file = Get-Item -LiteralPath $out
$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $out).Hash.ToLowerInvariant()
Step "EXE_PATH=$($file.FullName)"
Step "EXE_BYTES=$($file.Length)"
Step "EXE_SHA256=$hash"
Step "EXIT_VERIFY=0"
exit 0
