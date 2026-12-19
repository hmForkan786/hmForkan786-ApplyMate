<#
.SYNOPSIS
  ApplyMate local runtime diagnostics: service health, ports, and configuration targets.

.DESCRIPTION
  Reports managed runtime state, listening ports, configured targets, and health
  probes for backend/frontend/worker. Phase 6.1 behavior:
  - Handles missing/malformed/outdated runtime state safely (read-only; never
    overwrites state).
  - Resolves active backend URL from verified managed runtime records when
    available, otherwise uses configured target (backend/.env APP_URL).
  - Probes actual managed frontend/worker endpoints when managed, otherwise
    configured/default endpoints.
  - Distinguishes managed, unmanaged, stale, unreachable, and application-error
    states, and reports proxy-target mismatch accurately.
  - Does NOT expose secrets, tokens, passwords, or raw sensitive .env values.

  State file: $env:TEMP\applymate-runtime\services.json
#>
[CmdletBinding()]
param(
  [string]$ProbeBackendUrl = '',
  [string]$ProbeFrontendUrl = '',
  [string]$ProbeWorkerUrl = ''
)

$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
$StateFile = Join-Path (Join-Path $env:TEMP 'applymate-runtime') 'services.json'

function Read-State {
  $empty = @{ version = 2; services = @{}; meta = @{} }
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
    return @{ version = 0; services = @{}; meta = @{}; state_error = 'malformed_or_unreadable'; state_error_detail = $_.Exception.Message }
  }
}

function Read-DotEnvMap([string]$path) {
  $map = @{}
  if (-not (Test-Path $path)) { return $map }
  foreach ($line in Get-Content $path -ErrorAction SilentlyContinue) {
    if ($line -match '^\s*#') { continue }
    if ($line -match '^\s*([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)\s*$') {
      $key = $Matches[1]; $val = $Matches[2]
      if ($val.Length -ge 2 -and (($val.StartsWith('"') -and $val.EndsWith('"')) -or ($val.StartsWith("'") -and $val.EndsWith("'")))) {
        $val = $val.Substring(1, $val.Length - 2)
      }
      $map[$key] = $val
    }
  }
  return $map
}

function Mask-Value([string]$key, [string]$value) {
  $sensitive = @('APP_KEY','DB_PASSWORD','PASSWORD','TOKEN','SECRET','KEY','MAIL_PASSWORD','AWS_SECRET_ACCESS_KEY')
  foreach ($s in $sensitive) {
    if ($key.ToUpper().Contains($s)) { if ($value) { return '[set]' } else { return '[empty]' } }
  }
  return $value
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
  if (-not $cur) { return $false }
  if ($rec.start_time -and $cur.start_time -and ([string]$rec.start_time -ne [string]$cur.start_time)) { return $false }
  if ($rec.executable -and $cur.executable -and ($rec.executable -ne $cur.executable)) { return $false }
  if ($rec.command -and $cur.command -and ($rec.command -ne $cur.command)) { return $false }
  return $true
}

function Get-ServiceRecords([object]$svc) {
  $list = @()
  if (-not $svc) { return $list }
  if ($svc.processes) { foreach ($pr in @($svc.processes)) { $list += $pr } }
  elseif ($svc.pid) { $list += @{ pid = $svc.pid; port = $svc.port; role = 'wrapper'; start_time = $svc.process_start_time; executable = $svc.executable; command = $svc.command } }
  return @($list)
}

function Get-ManagedStatus([object]$svc) {
  # Classify managed record against live processes: verified-running, stale-record, or identity-mismatch.
  $recs = Get-ServiceRecords -svc $svc
  if ($recs.Count -eq 0) { return @{ state = 'none'; verified = @(); mismatched = @(); missing = @() } }
  $verified = @(); $mismatched = @(); $missing = @()
  foreach ($r in $recs) {
    try { $procId = [int]$r.pid } catch { continue }
    $cur = Get-ProcInfo -procId $procId
    if (-not $cur) { $missing += $procId; continue }
    if (Test-IdentityMatch -rec $r -cur $cur) { $verified += $procId } else { $mismatched += $procId }
  }
  $state = 'stale-record'
  if ($verified.Count -gt 0) { $state = 'verified-running' }
  elseif ($mismatched.Count -gt 0) { $state = 'identity-mismatch' }
  elseif ($missing.Count -gt 0) { $state = 'stale-record' }
  return @{ state = $state; verified = @($verified | Select-Object -Unique); mismatched = @($mismatched | Select-Object -Unique); missing = @($missing | Select-Object -Unique) }
}

function Probe-Http([string]$url, [string]$label) {
  try {
    $resp = Invoke-WebRequest -Uri $url -UseBasicParsing -TimeoutSec 5
    $code = [int]$resp.StatusCode
    $kind = if ($code -ge 500) { 'application-error' } else { 'reachable' }
    return @{ ok = $true; status = $code; kind = $kind; detail = "$label reachable (HTTP $code)" }
  } catch {
    $status = $null
    try { if ($_.Exception.Response) { $status = [int]$_.Exception.Response.StatusCode } } catch {}
    if ($status) {
      $kind = if ($status -ge 500) { 'application-error' } else { 'reachable' }
      $note = if ($status -ge 500) { 'application-level error, not an unreachable service' } else { 'HTTP response received' }
      return @{ ok = $true; status = $status; kind = $kind; detail = "$label reachable but returned HTTP $status ($note)" }
    }
    return @{ ok = $false; status = $null; kind = 'unreachable'; detail = "$label unreachable (connection failed or timed out)" }
  }
}

function Url-Port([string]$url, [int]$fallback) {
  try { $u = [Uri]$url; if ($u.Port -gt 0) { return $u.Port } } catch {}
  return $fallback
}

$backendEnv = Read-DotEnvMap (Join-Path $Root 'backend\.env')
$frontendEnv = Read-DotEnvMap (Join-Path $Root 'frontend\.env')
$workerEnv = Read-DotEnvMap (Join-Path $Root 'worker\.env')
$state = Read-State
$services = if ($state.ContainsKey('services') -and $state.services -is [hashtable]) { $state.services } else { @{} }

$configBackend = if ($backendEnv['APP_URL']) { $backendEnv['APP_URL'] } else { 'http://127.0.0.1:8000' }
$configWorker  = if ($backendEnv['BROWSER_WORKER_URL']) { $backendEnv['BROWSER_WORKER_URL'] } else { 'http://127.0.0.1:8100' }
$configFrontend = 'http://localhost:5173'

$backendSvc = $services['backend']; $frontendSvc = $services['frontend']; $workerSvc = $services['worker']
$backendMs = Get-ManagedStatus -svc $backendSvc
$frontendMs = Get-ManagedStatus -svc $frontendSvc
$workerMs = Get-ManagedStatus -svc $workerSvc

# Resolve active endpoints: prefer verified managed runtime records, else configured.
$activeBackend  = if (-not $ProbeBackendUrl  -and $backendMs.state -eq 'verified-running'  -and $backendSvc.url)  { $backendSvc.url }  else { if ($ProbeBackendUrl)  { $ProbeBackendUrl }  else { $configBackend } }
$activeFrontend = if (-not $ProbeFrontendUrl -and $frontendMs.state -eq 'verified-running' -and $frontendSvc.url) { $frontendSvc.url } else { if ($ProbeFrontendUrl) { $ProbeFrontendUrl } else { $configFrontend } }
$activeWorker   = if (-not $ProbeWorkerUrl   -and $workerMs.state -eq 'verified-running'   -and $workerSvc.url)   { $workerSvc.url }   else { if ($ProbeWorkerUrl)   { $ProbeWorkerUrl }   else { $configWorker } }

$backendPort  = if ($backendSvc -and $backendSvc.port)  { [int]$backendSvc.port }  else { Url-Port $activeBackend 8000 }
$frontendPort = if ($frontendSvc -and $frontendSvc.port){ [int]$frontendSvc.port } else { Url-Port $activeFrontend 5173 }
$workerPort   = if ($workerSvc -and $workerSvc.port)    { [int]$workerSvc.port }   else { Url-Port $activeWorker 8100 }

Write-Host "=== ApplyMate Runtime Diagnostics ===" -ForegroundColor Cyan
Write-Host ("Time: {0}" -f (Get-Date).ToString('s'))
if ($state.ContainsKey('state_error') -and $state.state_error) {
  Write-Host "[WARN] Runtime state missing/malformed/unreadable ($($state.state_error_detail)). State treated as empty (read-only)." -ForegroundColor Yellow
}
Write-Host ""

Write-Host "--- Configured targets (sensitive values masked) ---" -ForegroundColor Cyan
$proxyTarget = if ($frontendEnv['VITE_API_PROXY_TARGET']) { $frontendEnv['VITE_API_PROXY_TARGET'] } else { 'http://127.0.0.1:8000 (vite default)' }
Write-Host "Backend APP_URL (configured):             $configBackend"
Write-Host "Frontend VITE_API_PROXY_TARGET (.env):    $proxyTarget"
Write-Host "Browser worker URL (configured):          $configWorker"
Write-Host "Browser worker token (backend/.env):      $(Mask-Value 'BROWSER_WORKER_TOKEN' $backendEnv['BROWSER_WORKER_TOKEN'])"
Write-Host "Worker bind (worker/.env):                host=$($workerEnv['WORKER_HOST']) port=$($workerEnv['WORKER_PORT'])"
Write-Host "Worker token (worker/.env):               $(Mask-Value 'WORKER_TOKEN' $workerEnv['WORKER_TOKEN'])"
Write-Host "SPA stateful domains configured:          $(if($backendEnv['SANCTUM_STATEFUL_DOMAINS']){'yes'}else{'(not set in .env)'})"
Write-Host "Session driver/domain:                    driver=$($backendEnv['SESSION_DRIVER']) domain=$($backendEnv['SESSION_DOMAIN'])"
Write-Host ""

Write-Host "--- Active (resolved) probe targets ---" -ForegroundColor Cyan
Write-Host "Backend probe target:  $activeBackend  $(if($backendMs.state -eq 'verified-running'){'[from verified managed runtime]'}else{'[configured/default]'})"
Write-Host "Frontend probe target: $activeFrontend $(if($frontendMs.state -eq 'verified-running'){'[from verified managed runtime]'}else{'[configured/default]'})"
Write-Host "Worker probe target:   $activeWorker   $(if($workerMs.state -eq 'verified-running'){'[from verified managed runtime]'}else{'[configured/default]'})"
if ($frontendSvc -and $frontendSvc.proxy_target) { Write-Host "Managed frontend proxy target:            $($frontendSvc.proxy_target)" }
Write-Host ""

function Report-Port([string]$name, [int]$port, [hashtable]$ms, [object]$svc) {
  $listeners = @(Get-ListeningPids -port $port)
  if ($listeners.Count -eq 0) {
    if ($ms.state -eq 'verified-running') { return "free (managed record stale?)" }
    if ($ms.state -eq 'stale-record') { return "free (stale managed record, process not running)" }
    if ($ms.state -eq 'identity-mismatch') { return "free (managed record PID identity mismatch / possible reuse)" }
    return 'free'
  }
  $verified = @($ms.verified)
  $managedListeners = @($listeners | Where-Object { $verified -contains $_ })
  $unmanagedListeners = @($listeners | Where-Object { $verified -notcontains $_ })
  $parts = @()
  if ($managedListeners.Count -gt 0) { $parts += "managed/verified PID(s): $($managedListeners -join ', ')" }
  if ($unmanagedListeners.Count -gt 0) { $parts += "unmanaged/possibly stale PID(s): $($unmanagedListeners -join ', ')" }
  if ($ms.state -eq 'identity-mismatch') { $parts += "recorded PID identity mismatch: $($ms.mismatched -join ', ')" }
  if ($ms.state -eq 'stale-record' -and $ms.missing.Count -gt 0) { $parts += "stale missing recorded PID(s): $($ms.missing -join ', ')" }
  return "listening (" + ($parts -join '; ') + ")"
}

Write-Host "--- Port & process status ---" -ForegroundColor Cyan
Write-Host "Backend  port ${backendPort}:  $(Report-Port 'backend' $backendPort $backendMs $backendSvc)"
Write-Host "Frontend port ${frontendPort}: $(Report-Port 'frontend' $frontendPort $frontendMs $frontendSvc)"
Write-Host "Worker   port ${workerPort}:   $(Report-Port 'worker' $workerPort $workerMs $workerSvc)"
foreach ($pair in @(@{n='backend';s=$backendSvc;m=$backendMs}, @{n='frontend';s=$frontendSvc;m=$frontendMs}, @{n='worker';s=$workerSvc;m=$workerMs})) {
  if ($pair.s) {
    $vp = if ($pair.m.verified.Count){$pair.m.verified -join ','}else{'none'}
    Write-Host ("Managed {0}: state={1} verified=[{2}] url={3}" -f $pair.n, $pair.m.state, $vp, $pair.s.url) -ForegroundColor DarkGray
  }
}
Write-Host ""

Write-Host "--- Health probes (actual resolved endpoints) ---" -ForegroundColor Cyan
$bh = Probe-Http "$($activeBackend.TrimEnd('/'))/up" 'Backend /up'
Write-Host "Backend:  $($bh.detail)"
$fh = Probe-Http $activeFrontend 'Frontend'
Write-Host "Frontend: $($fh.detail)"
$wh = Probe-Http "$($activeWorker.TrimEnd('/'))/health" 'Worker /health'
Write-Host "Worker:   $($wh.detail)"
Write-Host ""

Write-Host "--- Queue diagnostics (read-only, DB-backed) ---" -ForegroundColor Cyan
# Operational queue visibility: report pending/failed counts and safe guidance.
# Read-only only (no queue processing). Never process unknown pre-existing pending jobs.
try {
  $backendDir = Join-Path $Root 'backend'
  if ((Test-Path (Join-Path $backendDir 'artisan')) -and (Get-Command php -ErrorAction SilentlyContinue)) {
    $prevEap = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    Push-Location $backendDir
    try {
      # Minimal read-only query via artisan tinker; output is a single JSON line.
      $expr = "echo json_encode(['pending'=>DB::table('jobs')->count(),'failed'=>DB::table('failed_jobs')->count(),'pending_default'=>DB::table('jobs')->where('queue','default')->count()]);"
      $queueOut = & php artisan tinker --execute=$expr 2>$null
    } finally {
      Pop-Location
      $ErrorActionPreference = $prevEap
    }
    $jsonLine = $null
    if ($queueOut) {
      foreach ($line in @($queueOut)) {
        $s = [string]$line
        if ($s -match '^\s*\{.*\}\s*$') { $jsonLine = $s; break }
      }
      if (-not $jsonLine -and $queueOut -is [string] -and $queueOut -match '\{.*\}') { $jsonLine = $Matches[0] }
    }
    if ($jsonLine) {
      $q = $null; try { $q = $jsonLine | ConvertFrom-Json } catch {}
      if ($q) {
        Write-Host "Pending jobs (all queues): $($q.pending)  (default: $($q.pending_default))"
        Write-Host "Failed jobs: $($q.failed)"
        if ([int]$q.pending -gt 0) {
          Write-Host "[NOTE] Pending jobs exist. Never process unknown pre-existing pending jobs." -ForegroundColor Yellow
          Write-Host "       For safe verification, dispatch to a dedicated isolated queue and run: php artisan queue:work --once --queue=<isolated_queue> --stop-when-empty" -ForegroundColor Yellow
        }
        if ([int]$q.failed -gt 0) {
          Write-Host "[NOTE] Failed jobs present. Inspect with 'php artisan queue:failed' before any retry; do not blindly retry unknown jobs." -ForegroundColor Yellow
        }
      } else {
        Write-Host "Queue diagnostics unavailable (could not parse DB status)." -ForegroundColor DarkGray
      }
    } else {
      Write-Host "Queue diagnostics unavailable (DB/app not reachable from CLI)." -ForegroundColor DarkGray
    }
  } else {
    Write-Host "Queue diagnostics unavailable (php/artisan not found)." -ForegroundColor DarkGray
  }
} catch {
  Write-Host "Queue diagnostics unavailable (read-only check failed)." -ForegroundColor DarkGray
}
Write-Host ""

Write-Host "--- Schema readiness (read-only) ---" -ForegroundColor Cyan
# Report pending migrations without automatically applying them.
try {
  $backendDir = Join-Path $Root 'backend'
  if ((Test-Path (Join-Path $backendDir 'artisan')) -and (Get-Command php -ErrorAction SilentlyContinue)) {
    $prevEap = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    Push-Location $backendDir
    try {
      $migOut = & php artisan migrate:status 2>$null
    } finally {
      Pop-Location
      $ErrorActionPreference = $prevEap
    }
    $pending = @()
    if ($migOut) {
      foreach ($line in @($migOut)) {
        $s = [string]$line
        if ($s -match '\bPending\b') { $pending += $s.Trim() }
      }
    }
    if ($pending.Count -gt 0) {
      Write-Host "Pending migrations detected ($($pending.Count)):" -ForegroundColor Yellow
      foreach ($p in $pending | Select-Object -First 10) { Write-Host "  - $p" -ForegroundColor Yellow }
      if ($pending.Count -gt 10) { Write-Host "  - ... (more pending)" -ForegroundColor Yellow }
      Write-Host "[NOTE] Review and apply only verified safe migrations explicitly (e.g. targeted --path). Never run migrate:fresh/db:wipe or blind applies." -ForegroundColor Yellow
    } else {
      Write-Host "No pending migrations reported."
    }
  } else {
    Write-Host "Schema readiness unavailable (php/artisan not found)." -ForegroundColor DarkGray
  }
} catch {
  Write-Host "Schema readiness unavailable (read-only check failed)." -ForegroundColor DarkGray
}
Write-Host ""

Write-Host "--- Interpretation ---" -ForegroundColor Cyan
# Unmanaged/stale listeners on resolved ports
foreach ($pair in @(@{n='backend';p=$backendPort;m=$backendMs}, @{n='frontend';p=$frontendPort;m=$frontendMs}, @{n='worker';p=$workerPort;m=$workerMs})) {
  $listeners = @(Get-ListeningPids -port $pair.p)
  $unmanaged = @($listeners | Where-Object { $pair.m.verified -notcontains $_ })
  if ($unmanaged.Count -gt 0) {
    Write-Host "[NOTE] $($pair.n) port $($pair.p) has unmanaged/possibly stale listener PID(s): $($unmanaged -join ', ')." -ForegroundColor Yellow
    Write-Host "       Not auto-terminated. If behavior is misleading, verify it targets the intended service or stop it manually only if safe." -ForegroundColor Yellow
  }
  if ($pair.m.state -eq 'identity-mismatch') {
    Write-Host "[NOTE] $($pair.n) managed record has PID identity mismatch (possible PID reuse): $($pair.m.mismatched -join ', '). Treated as unverified; not safe to stop automatically." -ForegroundColor Yellow
  }
  if ($pair.m.state -eq 'stale-record' -and $pair.m.missing.Count -gt 0) {
    Write-Host "[NOTE] $($pair.n) managed record is stale (recorded PID(s) not running): $($pair.m.missing -join ', ')." -ForegroundColor Yellow
  }
}

# Proxy mismatch reporting: compare effective frontend proxy target to active backend
$effectiveProxy = $null
if ($frontendSvc -and $frontendSvc.proxy_target) { $effectiveProxy = $frontendSvc.proxy_target }
elseif ($frontendEnv['VITE_API_PROXY_TARGET']) { $effectiveProxy = $frontendEnv['VITE_API_PROXY_TARGET'] }
if ($effectiveProxy -and $activeBackend -and ($effectiveProxy.TrimEnd('/') -ne $activeBackend.TrimEnd('/'))) {
  Write-Host "[NOTE] Frontend proxy target mismatch: effective proxy '$effectiveProxy' vs active backend '$activeBackend'." -ForegroundColor Yellow
  Write-Host "       Managed start-dev.ps1 sets proxy to its intended backend at launch; manual 'npm run dev' uses frontend/.env." -ForegroundColor Yellow
}

if ($bh.kind -eq 'unreachable') { Write-Host "[NOTE] Backend unreachable at active target. Start managed backend or verify host/port/service." -ForegroundColor Yellow }
elseif ($bh.kind -eq 'application-error') { Write-Host "[NOTE] Backend reachable but returned application error (HTTP $($bh.status)); not an unreachable/stale-port condition by itself." -ForegroundColor Yellow }
if ($wh.kind -eq 'unreachable') { Write-Host "[NOTE] Worker unreachable. Browser-task features needing the worker unavailable until started/healthy." -ForegroundColor Yellow }
elseif ($wh.kind -eq 'application-error') { Write-Host "[NOTE] Worker reachable but returned HTTP $($wh.status)." -ForegroundColor Yellow }
if ($fh.kind -eq 'unreachable') { Write-Host "[NOTE] Frontend unreachable at active target." -ForegroundColor Yellow }

if ($bh.kind -eq 'reachable' -and $fh.kind -eq 'reachable' -and $wh.kind -eq 'reachable') {
  Write-Host "[OK] Active backend/frontend/worker endpoints are reachable. For SPA auth, use the frontend whose proxy targets the intended backend." -ForegroundColor Green
}

Write-Host ""
Write-Host "Managed state file: $StateFile (read-only diagnostics)" -ForegroundColor DarkGray
Write-Host "No secrets or raw token values are displayed." -ForegroundColor DarkGray
Write-Host "Safe recovery: if a listener is unmanaged/stale, stop that specific known process manually only when safe; do not terminate unknown processes automatically." -ForegroundColor DarkGray

