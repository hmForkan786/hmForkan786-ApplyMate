<#
.SYNOPSIS
  Safely stop ApplyMate local development services started by start-dev.ps1.

.DESCRIPTION
  Stops ONLY verified ApplyMate-managed processes recorded in runtime state.
  Phase 6.1 safety behavior:
  - Uses recorded process identity (PID, start time, executable/command where
    available) to protect against PID reuse or mismatched processes.
  - Verifies identity before stopping; never stops unknown/unrelated processes.
  - Stops recorded listeners and wrappers for the managed service (no broad
    tree kill), and reports partial shutdown and any remaining listeners.
  - Never terminates unmanaged listeners or processes not verified as managed.
  - Handles missing/malformed/outdated runtime state safely without clobbering.

  State file: $env:TEMP\applymate-runtime\services.json
#>
[CmdletBinding()]
param(
  [switch]$Backend,
  [switch]$Frontend,
  [switch]$Worker
)

$ErrorActionPreference = 'Stop'
$StateDir = Join-Path $env:TEMP 'applymate-runtime'
$StateFile = Join-Path $StateDir 'services.json'
$StateVersion = 2

function Read-State {
  $empty = @{ version = $StateVersion; services = @{}; meta = @{} }
  if (-not (Test-Path $StateFile)) { return $empty }
  try {
    $raw = Get-Content $StateFile -Raw -ErrorAction Stop
    if (-not $raw -or -not $raw.Trim()) { return $empty }
    $obj = $raw | ConvertFrom-Json
    $ht = @{}
    foreach ($p in $obj.PSObject.Properties) { $ht[$p.Name] = $p.Value }
    if (-not $ht.ContainsKey('services') -or $null -eq $ht['services']) { $ht['services'] = @{} }
    if ($ht['services'] -isnot [hashtable]) {
      $svcHt = @{}
      foreach ($sp in $ht['services'].PSObject.Properties) { $svcHt[$sp.Name] = $sp.Value }
      $ht['services'] = $svcHt
    }
    if (-not $ht.ContainsKey('version')) { $ht['version'] = 1 }
    return $ht
  } catch {
    return @{ version = 0; services = @{}; meta = @{}; state_error = "malformed_or_unreadable"; state_error_detail = $_.Exception.Message }
  }
}

function Write-State([hashtable]$state) {
  if ($state.ContainsKey('state_error') -and $state.state_error) { return }
  if (-not (Test-Path $StateDir)) { New-Item -ItemType Directory -Path $StateDir -Force | Out-Null }
  $state['updated_at'] = (Get-Date).ToString('o')
  $state['version'] = $StateVersion
  $state | ConvertTo-Json -Depth 10 | Set-Content -Path $StateFile -Encoding UTF8
}

function Get-ProcInfo([int]$procId) {
  try {
    $p = Get-CimInstance Win32_Process -Filter "ProcessId=$procId" -ErrorAction Stop
    if (-not $p) { return $null }
    $st = $null
    try {
      if ($p.CreationDate) {
        if ($p.CreationDate -is [datetime]) { $st = $p.CreationDate.ToString('o') }
        else { $st = ([System.Management.ManagementDateTimeConverter]::ToDateTime([string]$p.CreationDate)).ToString('o') }
      }
    } catch { try { $st = [string]$p.CreationDate } catch { $st = $null } }
    return @{ pid = [int]$p.ProcessId; executable = [string]$p.ExecutablePath; name = [string]$p.Name; command = [string]$p.CommandLine; start_time = $st; parent_pid = [int]$p.ParentProcessId }
  } catch { return $null }
}

function Get-ListeningPids([int]$port) {
  try {
    $conns = Get-NetTCPConnection -LocalPort $port -State Listen -ErrorAction SilentlyContinue
    if (-not $conns) { return @() }
    return @($conns | Select-Object -ExpandProperty OwningProcess -Unique)
  } catch { return @() }
}

function Test-IdentityMatch([object]$rec, [hashtable]$cur) {
  # Verify a live process matches the recorded managed identity to prevent PID reuse.
  if (-not $cur) { return $false }
  if ($rec.start_time -and $cur.start_time -and ([string]$rec.start_time -ne [string]$cur.start_time)) { return $false }
  # If executable was recorded, require same executable path when both known.
  if ($rec.executable -and $cur.executable -and ($rec.executable -ne $cur.executable)) { return $false }
  # If command was recorded, require same command line when both known.
  if ($rec.command -and $cur.command -and ($rec.command -ne $cur.command)) { return $false }
  return $true
}

function Normalize-ProcRecords([object]$svc) {
  $list = @()
  if ($svc.processes) {
    foreach ($pr in @($svc.processes)) { $list += $pr }
  } elseif ($svc.pid) {
    # Backward compatibility with Phase 6.0 state shape.
    $list += @{ pid = $svc.pid; port = $svc.port; role = 'wrapper'; start_time = $svc.process_start_time; executable = $svc.executable; command = $svc.command }
  }
  # Stop listeners first, then wrappers, to reduce orphan listeners.
  $sorted = $list | Sort-Object @{ Expression = { if ($_.role -like '*listener*') { 0 } else { 1 } } }, @{ Expression = { [int]$_.pid } }
  return @($sorted)
}

function Stop-ManagedService([string]$name, [hashtable]$state) {
  if (-not $state.ContainsKey('services') -or -not $state.services.ContainsKey($name) -or -not $state.services[$name]) {
    Write-Host "[SKIP] No managed $name entry in runtime state." -ForegroundColor Yellow
    return
  }
  $svc = $state.services[$name]
  $records = Normalize-ProcRecords -svc $svc
  if ($records.Count -eq 0) {
    Write-Host "[SKIP] Managed $name has no recorded processes." -ForegroundColor Yellow
    $state.services.Remove($name) | Out-Null
    return
  }

  $stopped = @()
  $alreadyGone = @()
  $mismatch = @()
  $failed = @()
  $remainingVerified = @()

  foreach ($rec in $records) {
    $procId = $null
    try { $procId = [int]$rec.pid } catch { $procId = $null }
    if (-not $procId) { continue }
    $cur = Get-ProcInfo -procId $procId
    if (-not $cur) { $alreadyGone += $procId; continue }

    if (-not (Test-IdentityMatch -rec $rec -cur $cur)) {
      $mismatch += $procId
      Write-Host "[SKIP] $name PID $procId identity mismatch (possible PID reuse or different process). Not stopped." -ForegroundColor Yellow
      continue
    }

    try {
      Stop-Process -Id $procId -ErrorAction Stop
      $stopped += $procId
    } catch {
      $failed += $procId
      Write-Host "[WARN] Could not stop verified managed $name PID $procId ($($_.Exception.Message))." -ForegroundColor Yellow
    }
  }

  Start-Sleep -Milliseconds 900

  # Re-check: which verified recorded processes still alive, and which service-port listeners remain.
  foreach ($rec in $records) {
    try {
      $procId = [int]$rec.pid
      $cur = Get-ProcInfo -procId $procId
      if ($cur -and (Test-IdentityMatch -rec $rec -cur $cur)) { $remainingVerified += $procId }
    } catch {}
  }
  $remainingVerified = @($remainingVerified | Select-Object -Unique)

  $port = $null
  try { if ($svc.port) { $port = [int]$svc.port } } catch {}
  $remainingListeners = @()
  if ($port) { $remainingListeners = @(Get-ListeningPids -port $port) }

  # Summarize outcome clearly.
  if ($alreadyGone.Count -gt 0) { Write-Host "[OK] ${name}: recorded PID(s) already not running: $($alreadyGone -join ', ')." -ForegroundColor Green }
  if ($stopped.Count -gt 0) { Write-Host "[INFO] ${name}: stop requested for verified PID(s): $($stopped -join ', ')." -ForegroundColor Cyan }

  $partial = ($remainingVerified.Count -gt 0 -or $remainingListeners.Count -gt 0)
  if (-not $partial -and $mismatch.Count -eq 0 -and $failed.Count -eq 0) {
    Write-Host "[OK] $name stopped (verified managed processes exited, port $(if($port){$port}else{'n/a'}) has no listeners)." -ForegroundColor Green
    $state.services.Remove($name) | Out-Null
    return
  }

  if ($partial) {
    Write-Host "[WARN] ${name} partial shutdown." -ForegroundColor Yellow
    if ($remainingVerified.Count -gt 0) { Write-Host "       Verified managed PID(s) still running: $($remainingVerified -join ', '). Left untouched (no broad tree kill)." -ForegroundColor Yellow }
    if ($remainingListeners.Count -gt 0) { Write-Host "       Port $port listener PID(s) still present: $($remainingListeners -join ', '). Unmanaged/unknown listeners were not terminated." -ForegroundColor Yellow }
  }
  if ($mismatch.Count -gt 0) { Write-Host "       Identity-mismatched recorded PID(s) (not stopped): $($mismatch -join ', ')." -ForegroundColor Yellow }
  if ($failed.Count -gt 0) { Write-Host "       Stop failed for verified PID(s): $($failed -join ', ')." -ForegroundColor Yellow }

  # Keep service record if anything verified remains or mismatches exist (so diagnostics remain accurate);
  # remove only if nothing of concern remains.
  if ($remainingVerified.Count -eq 0 -and $mismatch.Count -eq 0) {
    # No verified managed processes remain; listeners (if any) are not verified-managed.
    $state.services.Remove($name) | Out-Null
  }
}

if (-not $Backend -and -not $Frontend -and -not $Worker) { $Backend = $true; $Frontend = $true; $Worker = $true }

$state = Read-State
if ($state.ContainsKey('state_error') -and $state.state_error) {
  Write-Host "[WARN] Runtime state file is missing/malformed/unreadable ($($state.state_error_detail)). Cannot safely identify managed processes." -ForegroundColor Yellow
  Write-Host "       No processes were stopped. Inspect state file manually if safe: $StateFile" -ForegroundColor Yellow
  exit 0
}
if (-not $state.ContainsKey('services') -or $state.services -isnot [hashtable]) { $state['services'] = @{} }

if ($Backend)  { Stop-ManagedService -name 'backend'  -state $state }
if ($Worker)   { Stop-ManagedService -name 'worker'   -state $state }
if ($Frontend) { Stop-ManagedService -name 'frontend' -state $state }

foreach ($k in @('backend_conflict','frontend_conflict','worker_conflict','worker_error')) {
  if ($state.ContainsKey($k)) { $state.Remove($k) | Out-Null }
}

Write-State -state $state
Write-Host "Runtime state updated: $StateFile" -ForegroundColor DarkGray
Write-Host "Run .\scripts\status-dev.ps1 to confirm ports/health and remaining listeners." -ForegroundColor DarkGray


