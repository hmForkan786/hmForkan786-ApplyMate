<#
.SYNOPSIS
  Safely start ApplyMate local development services (Laravel, Vite, Python worker).

.DESCRIPTION
  Starts only the requested services as background processes and records managed
  runtime state so stop-dev.ps1 can shut down only verified managed processes.
  NEVER terminates unknown or unrelated processes.

  Phase 6.1 enhancements:
  - Tracks wrapper and actual listener/process PIDs started by this managed startup.
  - Persists service, PID, port, executable/command, and start time where available.
  - Discovers listeners on service ports and associates them to this startup via
    process ancestry/identity (prevents claiming unrelated listeners).
  - Detects port conflicts with unmanaged listeners and does not kill anything.
  - Prevents duplicate managed startup for already-managed healthy/verified services.
  - Sets VITE_API_PROXY_TARGET for the Vite process to the intended backend URL
    (no .env modification). Does not expose secrets/tokens/.env values.

  State file: $env:TEMP\applymate-runtime\services.json

.PARAMETER Backend / Frontend / Worker  Select services (default: all).
.PARAMETER BackendPort   Laravel port (default 8000).
.PARAMETER FrontendPort  Vite port (default 5173).
.PARAMETER WorkerPort    Worker port (default 8100).
.PARAMETER BackendHost   Laravel host (default 127.0.0.1).
#>
[CmdletBinding()]
param(
  [switch]$Backend,
  [switch]$Frontend,
  [switch]$Worker,
  [int]$BackendPort = 8000,
  [int]$FrontendPort = 5173,
  [int]$WorkerPort = 8100,
  [string]$BackendHost = '127.0.0.1'
)

$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
$StateDir = Join-Path $env:TEMP 'applymate-runtime'
$StateFile = Join-Path $StateDir 'services.json'
$StateVersion = 2

function Ensure-StateDir {
  if (-not (Test-Path $StateDir)) { New-Item -ItemType Directory -Path $StateDir -Force | Out-Null }
}

function Read-State {
  # Safely read runtime state. Missing/empty -> empty state. Malformed/outdated ->
  # return a marked state without throwing, and do NOT allow callers to blindly
  # clobber the file except via explicit safe write path below.
  $empty = @{ version = $StateVersion; services = @{}; meta = @{} }
  if (-not (Test-Path $StateFile)) { return $empty }
  try {
    $raw = Get-Content $StateFile -Raw -ErrorAction Stop
    if (-not $raw -or -not $raw.Trim()) { return $empty }
    $obj = $raw | ConvertFrom-Json
    $ht = @{}
    foreach ($p in $obj.PSObject.Properties) { $ht[$p.Name] = $p.Value }
    if (-not $ht.ContainsKey('services') -or $null -eq $ht['services']) { $ht['services'] = @{} }
    # Normalize services PSCustomObject -> hashtable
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
  Ensure-StateDir
  # Never overwrite a malformed state file implicitly; preserve it for diagnosis.
  if ($state.ContainsKey('state_error') -and $state.state_error) { return }
  $state['updated_at'] = (Get-Date).ToString('o')
  $state['version'] = $StateVersion
  $state | ConvertTo-Json -Depth 10 | Set-Content -Path $StateFile -Encoding UTF8
}

function Get-ListeningPids([int]$port) {
  try {
    $conns = Get-NetTCPConnection -LocalPort $port -State Listen -ErrorAction SilentlyContinue
    if (-not $conns) { return @() }
    return @($conns | Select-Object -ExpandProperty OwningProcess -Unique)
  } catch { return @() }
}

function Get-ProcInfo([int]$procId) {
  # Best-effort process identity (executable, command, start time) for tracking/verification.
  try {
    $p = Get-CimInstance Win32_Process -Filter "ProcessId=$procId" -ErrorAction Stop
    if (-not $p) { return $null }
    $st = $null
    try {
      if ($p.CreationDate) {
        # Win32_Process CreationDate is CIM datetime; convert robustly across hosts.
        if ($p.CreationDate -is [datetime]) { $st = $p.CreationDate.ToString('o') }
        else { $st = ([System.Management.ManagementDateTimeConverter]::ToDateTime([string]$p.CreationDate)).ToString('o') }
      }
    } catch {
      try { $st = [string]$p.CreationDate } catch { $st = $null }
    }
    return @{
      pid = [int]$p.ProcessId
      executable = [string]$p.ExecutablePath
      name = [string]$p.Name
      command = [string]$p.CommandLine
      start_time = $st
      parent_pid = [int]$p.ParentProcessId
    }
  } catch { return $null }
}

function Get-AncestorPids([int]$procId, [int]$maxDepth = 6) {
  $result = @()
  $cur = $procId
  for ($i = 0; $i -lt $maxDepth; $i++) {
    $info = Get-ProcInfo -procId $cur
    if (-not $info -or -not $info.parent_pid -or $info.parent_pid -le 0) { break }
    $result += [int]$info.parent_pid
    if ($result -contains $cur) { break }
    $cur = [int]$info.parent_pid
  }
  return @($result | Select-Object -Unique)
}

function Is-AssociatedProcess([int]$candidatePid, [int]$wrapperPid) {
  if ($candidatePid -eq $wrapperPid) { return $true }
  $anc = @(Get-AncestorPids -procId $candidatePid)
  return ($anc -contains $wrapperPid)
}

function New-ProcRecord([int]$procId, [int]$port, [string]$role) {
  $info = Get-ProcInfo -procId $procId
  $rec = @{ pid = $procId; port = $port; role = $role }
  if ($info) {
    $rec.executable = $info.executable
    $rec.name = $info.name
    # Command lines for our known dev servers do not contain secrets; store for identity checks.
    $rec.command = $info.command
    $rec.start_time = $info.start_time
    $rec.parent_pid = $info.parent_pid
  }
  return $rec
}

function Discover-ManagedProcesses([int]$wrapperPid, [int]$port, [string]$serviceName = '', [string]$startedAtIso = '') {
  # Collect wrapper + actual port listeners started by this managed startup.
  # Association priority: process ancestry (descendant of wrapper). Fallback: the
  # listener's command line explicitly targets this service port and matches known
  # service markers and was started near this managed launch (handles wrappers whose
  # intermediate parents exit). We never claim unrelated listeners.
  $procs = @{}
  $procs[[string]$wrapperPid] = (New-ProcRecord -procId $wrapperPid -port $null -role 'wrapper')
  $startedAt = $null
  try { if ($startedAtIso) { $startedAt = [datetime]::Parse($startedAtIso) } } catch { $startedAt = $null }
  foreach ($lp in @(Get-ListeningPids -port $port)) {
    $associated = $false
    if (Is-AssociatedProcess -candidatePid $lp -wrapperPid $wrapperPid) { $associated = $true }
    if (-not $associated) {
      $info = Get-ProcInfo -procId $lp
      if ($info -and $info.command) {
        $cmd = [string]$info.command
        $hasPort = ($cmd -match "(--port[= ]+$port\b)" -or $cmd -match "(:$port\b)" -or $cmd -match "(\s$port\b)")
        $marker = $false
        switch ($serviceName) {
          'frontend' { $marker = ($cmd -match 'vite' -or $cmd -match 'npm run dev') }
          'backend'  { $marker = ($cmd -match 'artisan' -and $cmd -match 'serve') }
          'worker'   { $marker = ($cmd -match 'uvicorn') }
          default    { $marker = $hasPort }
        }
        $recent = $true
        if ($startedAt -and $info.start_time) {
          try { $pst = [datetime]::Parse([string]$info.start_time); $recent = ($pst -ge $startedAt.AddSeconds(-5) -and $pst -le $startedAt.AddMinutes(2)) } catch { $recent = $true }
        }
        if ($hasPort -and $marker -and $recent) { $associated = $true }
      }
    }
    if ($associated) {
      $procs[[string]$lp] = (New-ProcRecord -procId $lp -port $port -role 'listener')
    }
  }
  $wk = [string]$wrapperPid
  if ($procs.ContainsKey($wk) -and $procs[$wk].port) { $procs[$wk].role = 'wrapper_listener' }
  return @($procs.Values)
}

function Test-VerifiedManagedAlive([object]$svc) {
  # A service is considered managed-running if any recorded process is alive AND
  # still matches its recorded identity (basic PID reuse guard).
  if (-not $svc) { return $false }
  $plist = @()
  if ($svc.processes) { $plist = @($svc.processes) }
  elseif ($svc.pid) { $plist = @(@{ pid = $svc.pid; start_time = $svc.process_start_time; executable = $svc.executable; command = $svc.command }) }
  foreach ($pr in $plist) {
    try {
      $procId = [int]$pr.pid
      $cur = Get-ProcInfo -procId $procId
      if (-not $cur) { continue }
      # If we recorded a start time, require it to match (PID reuse protection).
      if ($pr.start_time -and $cur.start_time -and ([string]$pr.start_time -ne [string]$cur.start_time)) { continue }
      return $true
    } catch { continue }
  }
  return $false
}

function Assert-PortAvailable([string]$name, [int]$port, [hashtable]$state) {
  $listeners = @(Get-ListeningPids -port $port)
  $svc = $null
  if ($state.ContainsKey('services') -and $state.services.ContainsKey($name)) { $svc = $state.services[$name] }

  if ($listeners.Count -eq 0) { return @{ ok = $true } }

  # Allow skip only when listeners are verified-managed for this service.
  if ($svc -and (Test-VerifiedManagedAlive -svc $svc)) {
    $managedPids = @()
    if ($svc.processes) { foreach ($pr in @($svc.processes)) { if ($pr.pid) { $managedPids += [int]$pr.pid } } }
    elseif ($svc.pid) { $managedPids += [int]$svc.pid }
    $overlap = @($listeners | Where-Object { $managedPids -contains $_ })
    if ($overlap.Count -gt 0) {
      Write-Host "[SKIP] $name already running as managed (verified) on port $port (PID(s): $($overlap -join ', '))." -ForegroundColor Yellow
      return @{ ok = $false; reason = 'managed_running' }
    }
  }

  $procIdList = ($listeners -join ', ')
  Write-Host "[CONFLICT] Port $port for $name is already in use by PID(s): $procIdList." -ForegroundColor Red
  Write-Host "           Not a verified managed process for this service. No processes were terminated." -ForegroundColor Red
  Write-Host "           Stop the conflicting service manually if safe, or choose a different port, then retry." -ForegroundColor Red
  return @{ ok = $null; reason = 'conflict'; pids = $listeners }
}

if (-not $Backend -and -not $Frontend -and -not $Worker) { $Backend = $true; $Frontend = $true; $Worker = $true }

Ensure-StateDir
$state = Read-State
if (-not $state.ContainsKey('services') -or $state.services -isnot [hashtable]) { $state['services'] = @{} }

if ($state.ContainsKey('state_error') -and $state.state_error) {
  Write-Host "[WARN] Runtime state file is missing/malformed/unreadable ($($state.state_error_detail))." -ForegroundColor Yellow
  Write-Host "       Preserving existing file; managed startup records will not overwrite it automatically." -ForegroundColor Yellow
  Write-Host "       Inspect or remove the state file manually only if you are sure it is safe: $StateFile" -ForegroundColor Yellow
}

$backendUrl = "http://$BackendHost`:$BackendPort"
$frontendUrl = "http://localhost:$FrontendPort"
$workerUrl = "http://127.0.0.1:$WorkerPort"

function Register-ServiceState([string]$name, [hashtable]$record) {
  if ($state.ContainsKey('state_error') -and $state.state_error) { return }
  $state.services[$name] = $record
}

# --- Backend ---
if ($Backend) {
  $chk = Assert-PortAvailable -name 'backend' -port $BackendPort -state $state
  if ($chk.ok -eq $true) {
    $backendDir = Join-Path $Root 'backend'
    $args = @('artisan', 'serve', "--host=$BackendHost", "--port=$BackendPort")
    $proc = Start-Process -FilePath 'php' -ArgumentList $args -WorkingDirectory $backendDir -PassThru -WindowStyle Hidden
    $startedAt = (Get-Date).ToString('o')
    Start-Sleep -Seconds 3
    $healthy = $false
    try { $resp = Invoke-WebRequest -Uri "$backendUrl/up" -UseBasicParsing -TimeoutSec 5; if ($resp.StatusCode -ge 200 -and $resp.StatusCode -lt 500) { $healthy = $true } } catch {}
    $procs = Discover-ManagedProcesses -wrapperPid $proc.Id -port $BackendPort -serviceName 'backend' -startedAtIso $startedAt
    $rec = @{ service='backend'; host=$BackendHost; port=$BackendPort; url=$backendUrl; started_at=$startedAt; healthy=$healthy; processes=$procs; wrapper_pid=$proc.Id }
    Register-ServiceState -name 'backend' -record $rec
    if (Get-ProcInfo -procId $proc.Id) {
      $lp = @($procs | Where-Object { $_.role -like '*listener*' } | ForEach-Object { $_.pid })
      Write-Host "[OK] Backend started (wrapper PID $($proc.Id), listener PID(s): $(if($lp.Count){$lp -join ','}else{'n/a'})) at $backendUrl (health: $(if($healthy){'reachable'}else{'not yet reachable'}))" -ForegroundColor Green
    } else {
      Write-Host "[FAIL] Backend process exited immediately (PID $($proc.Id)). Check PHP/Laravel configuration." -ForegroundColor Red
    }
  } elseif ($null -eq $chk.ok) {
    $state['backend_conflict'] = @{ port = $BackendPort; detected_at = (Get-Date).ToString('o'); pids = @($chk.pids) }
  }
}

# --- Worker ---
if ($Worker) {
  $chk = Assert-PortAvailable -name 'worker' -port $WorkerPort -state $state
  if ($chk.ok -eq $true) {
    $workerDir = Join-Path $Root 'worker'
    $py = Join-Path $workerDir '.venv\Scripts\python.exe'
    if (-not (Test-Path $py)) {
      Write-Host "[FAIL] Worker Python venv not found at worker/.venv. Create it and install requirements before starting." -ForegroundColor Red
      $state['worker_error'] = @{ message = 'worker/.venv not found'; detected_at = (Get-Date).ToString('o') }
    } else {
      $args = @('-m', 'uvicorn', 'main:app', '--host', '127.0.0.1', '--port', "$WorkerPort")
      $proc = Start-Process -FilePath $py -ArgumentList $args -WorkingDirectory $workerDir -PassThru -WindowStyle Hidden
      $startedAt = (Get-Date).ToString('o')
      Start-Sleep -Seconds 3
      $healthy = $false
      try { $resp = Invoke-WebRequest -Uri "$workerUrl/health" -UseBasicParsing -TimeoutSec 5; if ($resp.StatusCode -eq 200) { $healthy = $true } } catch {}
      $procs = Discover-ManagedProcesses -wrapperPid $proc.Id -port $WorkerPort -serviceName 'worker' -startedAtIso $startedAt
      $rec = @{ service='worker'; host='127.0.0.1'; port=$WorkerPort; url=$workerUrl; started_at=$startedAt; healthy=$healthy; processes=$procs; wrapper_pid=$proc.Id }
      Register-ServiceState -name 'worker' -record $rec
      if (Get-ProcInfo -procId $proc.Id) {
        $lp = @($procs | Where-Object { $_.role -like '*listener*' } | ForEach-Object { $_.pid })
        Write-Host "[OK] Worker started (wrapper PID $($proc.Id), listener PID(s): $(if($lp.Count){$lp -join ','}else{'n/a'})) at $workerUrl (health: $(if($healthy){'ok'}else{'not yet reachable'}))" -ForegroundColor Green
      } else {
        Write-Host "[FAIL] Worker process exited immediately (PID $($proc.Id)). Check worker venv/dependencies." -ForegroundColor Red
      }
    }
  } elseif ($null -eq $chk.ok) {
    $state['worker_conflict'] = @{ port = $WorkerPort; detected_at = (Get-Date).ToString('o'); pids = @($chk.pids) }
  }
}

# --- Frontend ---
if ($Frontend) {
  $chk = Assert-PortAvailable -name 'frontend' -port $FrontendPort -state $state
  if ($chk.ok -eq $true) {
    $frontendDir = Join-Path $Root 'frontend'
    # Align proxy to intended backend for this managed runtime (no .env modification).
    $env:VITE_API_PROXY_TARGET = $backendUrl
    $args = @('/c', "npm run dev -- --port $FrontendPort")
    $proc = Start-Process -FilePath 'cmd.exe' -ArgumentList $args -WorkingDirectory $frontendDir -PassThru -WindowStyle Hidden
    $startedAt = (Get-Date).ToString('o')
    Start-Sleep -Seconds 5
    $healthy = $false
    try { $resp = Invoke-WebRequest -Uri $frontendUrl -UseBasicParsing -TimeoutSec 8; if ($resp.StatusCode -ge 200 -and $resp.StatusCode -lt 500) { $healthy = $true } } catch {}
    $procs = Discover-ManagedProcesses -wrapperPid $proc.Id -port $FrontendPort -serviceName 'frontend' -startedAtIso $startedAt
    $rec = @{ service='frontend'; port=$FrontendPort; url=$frontendUrl; proxy_target=$backendUrl; started_at=$startedAt; healthy=$healthy; processes=$procs; wrapper_pid=$proc.Id }
    Register-ServiceState -name 'frontend' -record $rec
    if (Get-ProcInfo -procId $proc.Id) {
      $lp = @($procs | Where-Object { $_.role -like '*listener*' } | ForEach-Object { $_.pid })
      Write-Host "[OK] Frontend started (wrapper PID $($proc.Id), listener PID(s): $(if($lp.Count){$lp -join ','}else{'n/a'})) at $frontendUrl (proxy -> $backendUrl, reachable: $(if($healthy){'yes'}else{'not yet'}))" -ForegroundColor Green
    } else {
      Write-Host "[FAIL] Frontend process exited immediately (PID $($proc.Id)). Check Node/npm/Vite configuration." -ForegroundColor Red
    }
  } elseif ($null -eq $chk.ok) {
    $state['frontend_conflict'] = @{ port = $FrontendPort; detected_at = (Get-Date).ToString('o'); pids = @($chk.pids) }
  }
}

Write-State -state $state
if ($state.ContainsKey('state_error') -and $state.state_error) {
  Write-Host "State file was not overwritten due to malformed/unreadable existing state." -ForegroundColor Yellow
} else {
  Write-Host "" 
  Write-Host "Runtime state saved to: $StateFile" -ForegroundColor DarkGray
  Write-Host "Use .\scripts\status-dev.ps1 to inspect health, and .\scripts\stop-dev.ps1 to stop verified managed services." -ForegroundColor DarkGray
}



