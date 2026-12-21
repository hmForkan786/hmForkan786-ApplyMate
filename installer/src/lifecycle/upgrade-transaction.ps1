<#
.SYNOPSIS
Safe ApplyMate upgrade transaction: detect, verify, preserve, stage, activate,
verify, commit, and roll back. Windows PowerShell 5.1 compatible.

.DESCRIPTION
The installer installs the new payload into a sibling staging directory. The
previous installation is never overwritten in place: it is renamed atomically
(same volume) to a sibling rollback directory before activation. Activation is
a second atomic rename. Two renames are NOT a single atomic transaction; each
state is journaled so an interrupted operation can be recovered idempotently.

The journal lives in %APPDATA%\ApplyMate\runtime-state and is never inside the
program tree. Rollback material is never deleted by this script.

Actions:
  Prepare   Detect fresh/upgrade, verify identity + old payload, stop runtime,
            preserve old installation, create/verify staging. Prints STAGING path.
  Commit    Verify staging payload, activate it, verify activated payload,
            mark COMMITTED (or perform rollback on activation failure).
  Rollback  Restore the preserved installation after an incomplete transaction.
  Confirm   Mark the transaction confirmed; rollback data is still retained.
  Status    Print the journal state as JSON.

Exit codes:
  0 success / status printed
  2 refused (identity, path, reparse, locked runtime, journal conflict)
  3 payload verification failed
  4 activation or rollback failure
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][ValidateSet('Prepare', 'Commit', 'Rollback', 'Confirm', 'Status')][string]$Action,
    [string]$InstallRoot,
    [string]$StagingDir,
    [string]$PythonExe,
    [switch]$Resume,
    # NSIS passes this for upgrades. The old tree is app-owned and is renamed
    # to the rollback sibling without being hashed: runtime-generated files
    # (notably Python __pycache__) are expected and must not block an upgrade.
    # The staged new payload is still verified before activation. The default
    # remains strict for tests and diagnostic callers.
    [switch]$SkipOldPayloadVerification
)

$ErrorActionPreference = 'Stop'
$STAGING_NAME = 'ApplyMate.staging'
$ROLLBACK_NAME = 'ApplyMate.rollback'
$FAILED_PREFIX = 'ApplyMate.failed-'
$JOURNAL_NAME = 'upgrade-transaction.json'
$STATES = @('DETECTED', 'PREFLIGHT_PASSED', 'BACKUP_CREATED', 'STAGING_READY',
            'PAYLOAD_VERIFIED', 'ACTIVATION_STARTED', 'ACTIVATED', 'COMMITTED',
            'ROLLBACK_STARTED', 'ROLLBACK_COMPLETED', 'ROLLBACK_FAILED')

function Get-ExtendedPath([string]$Path) {
    if ($Path.StartsWith('\\?\')) { return $Path }
    return '\\?\' + $Path
}

function Get-Canonical([string]$Path) {
    if ([string]::IsNullOrWhiteSpace($Path)) { throw 'empty_path' }
    if ($Path.IndexOf([char]0) -ge 0) { throw 'nul_in_path' }
    return [System.IO.Path]::GetFullPath($Path)
}

function Get-ApprovedRoot {
    $local = [Environment]::GetEnvironmentVariable('LOCALAPPDATA')
    if ([string]::IsNullOrWhiteSpace($local)) {
        $local = [Environment]::GetFolderPath('LocalApplicationData')
    }
    if ([string]::IsNullOrWhiteSpace($local)) { throw 'LOCALAPPDATA unavailable' }
    return [System.IO.Path]::GetFullPath((Join-Path $local 'Programs\ApplyMate')).TrimEnd('\')
}

function Test-ApprovedRoot([string]$Candidate) {
    if ([string]::IsNullOrWhiteSpace($Candidate)) { return $false }
    $raw = $Candidate.Replace('/', '\')
    if (-not [System.IO.Path]::IsPathRooted($raw)) { return $false }
    if ($raw -match '^[A-Za-z]:(?!\\)') { return $false }
    foreach ($segment in $raw.Split('\')) { if ($segment -eq '..') { return $false } }
    try { $full = Get-Canonical $Candidate } catch { return $false }
    if ($full -match '^[A-Za-z]:\\?$' -or $full.StartsWith('\\')) { return $false }
    return [string]::Equals($full.TrimEnd('\'), (Get-ApprovedRoot), [System.StringComparison]::OrdinalIgnoreCase)
}

function Assert-NoReparse([string]$Path) {
    if (-not [System.IO.Directory]::Exists((Get-ExtendedPath $Path))) { return }
    $attributes = [System.IO.File]::GetAttributes((Get-ExtendedPath $Path))
    if (($attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) { throw "reparse_point: $Path" }
    $stack = New-Object System.Collections.Stack
    $stack.Push((Get-ExtendedPath $Path))
    while ($stack.Count -gt 0) {
        $dir = [string]$stack.Pop()
        foreach ($item in [System.IO.Directory]::EnumerateFileSystemEntries($dir, '*', [System.IO.SearchOption]::TopDirectoryOnly)) {
            $attributes = [System.IO.File]::GetAttributes($item)
            if (($attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) { throw "reparse_point: $($item.Substring(4))" }
            if ([System.IO.Directory]::Exists($item)) { $stack.Push($item) }
        }
    }
}

function Write-Journal([string]$Path, $Journal) {
    $parent = [System.IO.Path]::GetDirectoryName($Path)
    if (-not [System.IO.Directory]::Exists((Get-ExtendedPath $parent))) {
        [System.IO.Directory]::CreateDirectory((Get-ExtendedPath $parent)) | Out-Null
    }
    $temporary = $Path + '.tmp'
    [System.IO.File]::WriteAllText(
        (Get-ExtendedPath $temporary),
        ($Journal | ConvertTo-Json -Depth 8),
        (New-Object System.Text.UTF8Encoding($false))
    )
    if ([System.IO.File]::Exists((Get-ExtendedPath $Path))) {
        [System.IO.File]::Delete((Get-ExtendedPath $Path))
    }
    [System.IO.File]::Move((Get-ExtendedPath $temporary), (Get-ExtendedPath $Path))
}

function Read-Journal([string]$Path) {
    if (-not [System.IO.File]::Exists((Get-ExtendedPath $Path))) { return $null }
    try {
        $parsed = [System.IO.File]::ReadAllText((Get-ExtendedPath $Path)) | ConvertFrom-Json
        # Convert to a hashtable so new keys (failed_copy, last_detail) can be
        # added idempotently under strict error handling.
        $hash = @{}
        foreach ($property in $parsed.PSObject.Properties) { $hash[$property.Name] = $property.Value }
        return $hash
    } catch { throw 'journal_invalid' }
}

function New-TransactionId {
    return [guid]::NewGuid().ToString('N').Substring(0, 16)
}

function Get-FileSha256([string]$Path) {
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        $stream = [System.IO.File]::OpenRead((Get-ExtendedPath $Path))
        try { return [System.BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-', '').ToLowerInvariant() }
        finally { $stream.Dispose() }
    } finally { $sha.Dispose() }
}

function Get-Version([string]$Root) {
    $file = [System.IO.Path]::Combine($Root.TrimEnd('\') + '\', 'version.txt')
    if (-not [System.IO.File]::Exists((Get-ExtendedPath $file))) { return '' }
    return ([System.IO.File]::ReadAllText((Get-ExtendedPath $file))).Trim()
}

function Get-PreservedSiblingPath([string]$Path) {
    $parent = [System.IO.Path]::GetDirectoryName($Path)
    $leaf = [System.IO.Path]::GetFileName($Path)
    $stamp = [DateTime]::Now.ToString('yyyyMMdd-HHmmss')
    $candidate = [System.IO.Path]::Combine($parent, "$leaf-preserved-$stamp")
    $suffix = 1
    while ([System.IO.Directory]::Exists((Get-ExtendedPath $candidate)) -or
           [System.IO.File]::Exists((Get-ExtendedPath $candidate))) {
        $candidate = [System.IO.Path]::Combine($parent, "$leaf-preserved-$stamp-$suffix")
        $suffix++
    }
    return $candidate
}

function Move-ToPreservedSibling([string]$Path) {
    $target = Get-PreservedSiblingPath $Path
    if ([System.IO.Directory]::Exists((Get-ExtendedPath $Path))) {
        [System.IO.Directory]::Move((Get-ExtendedPath $Path), (Get-ExtendedPath $target))
    } else {
        [System.IO.File]::Move((Get-ExtendedPath $Path), (Get-ExtendedPath $target))
    }
    return $target
}

function Test-InstallIdentity([string]$Root, [string]$StateDir) {
    $installFile = [System.IO.Path]::Combine($StateDir, 'install.id')
    if (-not [System.IO.File]::Exists((Get-ExtendedPath $installFile))) { return $false }
    foreach ($line in [System.IO.File]::ReadAllLines((Get-ExtendedPath $installFile))) {
        if ($line.StartsWith('install_id=')) {
            $value = $line.Substring(11).Trim()
            return ($value.Length -eq 16 -and $value -match '^[0-9a-f]{16}$')
        }
    }
    return $false
}

function Invoke-Verifier([string]$Root, [string]$Verifier) {
    if (-not [System.IO.File]::Exists((Get-ExtendedPath $Verifier))) { throw "verifier_missing: $Verifier" }
    $lines = & $Verifier -InstallDir $Root 2>&1
    $code = $LASTEXITCODE
    foreach ($line in $lines) { [Console]::Out.WriteLine([string]$line) }
    return $code
}

function Stop-Runtime([string]$Root, [string]$StateDir, [string]$Python) {
    $orchestrator = [System.IO.Path]::Combine($Root.TrimEnd('\') + '\', 'app\worker\runtime_orchestrator.py')
    if (-not (Test-ApprovedRoot $Root)) { throw 'runtime_stop_unapproved_root' }
    if (-not [System.IO.File]::Exists((Get-ExtendedPath $orchestrator))) {
        # No orchestrator means no managed runtime can be running in this tree.
        return 0
    }
    if ([string]::IsNullOrWhiteSpace($Python)) {
        throw 'runtime_stop_python_unavailable'
    }
    $lines = & $Python $orchestrator stop --install-root $Root --user-data-root ([System.IO.Path]::GetDirectoryName($StateDir)) 2>&1
    $code = $LASTEXITCODE
    foreach ($line in $lines) { [Console]::Out.WriteLine([string]$line) }
    return $code
}

function Get-GuiProcessIds([string]$Root) {
    $guiPath = [System.IO.Path]::Combine($Root.TrimEnd('\') + '\', 'ApplyMate.exe')
    $ids = @()
    foreach ($info in @(Get-CimInstance Win32_Process -Filter "Name='ApplyMate.exe'" -ErrorAction SilentlyContinue)) {
        $exe = [string]$info.ExecutablePath
        if (-not [string]::IsNullOrWhiteSpace($exe) -and
            [string]::Equals($exe, $guiPath, [System.StringComparison]::OrdinalIgnoreCase)) {
            $ids += [int]$info.ProcessId
        }
    }
    return $ids
}

function Close-InstallGui([string]$Root) {
    $running = @(Get-GuiProcessIds $Root)
    if ($running.Count -eq 0) { return $true }
    foreach ($procId in $running) {
        $process = Get-Process -Id $procId -ErrorAction SilentlyContinue
        if ($null -ne $process -and $process.MainWindowHandle -ne 0) {
            [void]$process.CloseMainWindow()
        }
    }
    $deadline = (Get-Date).AddSeconds(20)
    while ((Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 500
        if (@(Get-GuiProcessIds $Root).Count -eq 0) { return $true }
    }
    # The shell occasionally destroys its window but keeps the process alive
    # after the runtime was stopped. It is a stateless frontend and the runtime
    # is already stopped: terminate only the verified executable under the
    # approved root after the graceful close window elapsed.
    foreach ($procId in @(Get-GuiProcessIds $Root)) {
        try {
            $process = Get-Process -Id $procId -ErrorAction Stop
            $process.Kill()
        } catch { }
    }
    $deadline = (Get-Date).AddSeconds(10)
    while ((Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 500
        if (@(Get-GuiProcessIds $Root).Count -eq 0) {
            [Console]::Out.WriteLine('application_closed_forcefully=true')
            return $true
        }
    }
    return $false
}

function Get-InstallProcesses([string]$Root) {
    $running = New-Object System.Collections.Generic.List[object]
    $rootPrefix = $Root.TrimEnd('\') + '\'
    foreach ($info in @(Get-CimInstance Win32_Process -ErrorAction SilentlyContinue)) {
        $exe = [string]$info.ExecutablePath
        if ([string]::IsNullOrWhiteSpace($exe)) { continue }
        if (-not $exe.StartsWith($rootPrefix, [System.StringComparison]::OrdinalIgnoreCase)) { continue }
        $running.Add([pscustomobject]@{ Id = [int]$info.ProcessId; Name = [string]$info.Name; Path = $exe })
    }
    return $running
}

function Wait-InstallQuiescent([string]$Root, [int]$TimeoutSeconds) {
    # Closing the desktop shell lets its launcher run one final orchestrator
    # stop. That short-lived Python process and any WebView2 children still hold
    # handles inside the install root, so the root rename must wait for them.
    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    while ($true) {
        if (@(Get-InstallProcesses $Root).Count -eq 0) { return $true }
        if ((Get-Date) -ge $deadline) { return $false }
        Start-Sleep -Milliseconds 500
    }
}

function Set-JournalState($Journal, [string]$State, [string]$Detail = '') {
    $Journal.state = $State
    $Journal.updated_at = [DateTime]::UtcNow.ToString('o')
    if ($Detail -ne '') { $Journal.last_detail = $Detail }
    return $Journal
}

function Resolve-Paths {
    $root = Get-ApprovedRoot
    $parent = [System.IO.Path]::GetDirectoryName($root)
    return @{
        Root = $root
        Parent = $parent
        Staging = [System.IO.Path]::Combine($parent, $STAGING_NAME)
        Rollback = [System.IO.Path]::Combine($parent, $ROLLBACK_NAME)
        AppData = [Environment]::GetEnvironmentVariable('APPDATA')
    }
}

$paths = Resolve-Paths
$stateDir = Join-Path $paths.AppData 'ApplyMate\runtime-state'
$journalPath = Join-Path $stateDir $JOURNAL_NAME
$verifier = Join-Path $paths.Root 'installer\verify_payload.ps1'

try {
    # NSIS launches this script with the staging/install directory as its
    # working directory; renaming that tree would fail. Move to the parent
    # when it exists (it always does by activation time).
    if ([System.IO.Directory]::Exists($paths.Parent)) {
        [System.Environment]::CurrentDirectory = $paths.Parent
    }
    switch ($Action) {
        'Status' {
            $journal = Read-Journal $journalPath
            if ($null -eq $journal) { Write-Output 'status=NO_TRANSACTION'; exit 0 }
            Write-Output ($journal | ConvertTo-Json -Depth 8 -Compress)
            exit 0
        }

        'Prepare' {
            Assert-NoReparse $paths.Parent
            $journal = Read-Journal $journalPath
            $completedStates = @('COMMITTED', 'CONFIRMED', 'ROLLBACK_COMPLETED')
            $journalIsCompleted = ($null -eq $journal) -or ($completedStates -contains [string]$journal.state)
            # A refusal before the backup rename leaves PREFLIGHT_PASSED (or
            # DETECTED) in the journal while the live root is untouched. That
            # transaction is inert; do not let it block every future upgrade.
            $inertPreflight = $false
            if ($null -ne $journal -and @('DETECTED', 'PREFLIGHT_PASSED') -contains [string]$journal.state) {
                if ([System.IO.Directory]::Exists((Get-ExtendedPath $paths.Root))) {
                    $inertPreflight = $true
                    $journalIsCompleted = $true
                }
            }
            if ($null -ne $journal -and -not $journalIsCompleted -and -not $Resume) {
                Write-Output "upgrade_refused=incomplete_transaction state=$($journal.state)"
                exit 2
            }

            # A completed transaction leaves its rollback copy (and possibly a
            # staging tree) behind. Both are preserved as dated siblings in the
            # final backup phase, after the runtime is stopped.
            if ($journalIsCompleted) {
                # Start a fresh transaction. Reusing the committed journal would
                # carry activated/confirmed=true into the new upgrade.
                $journal = @{
                    schema_version = 1
                    transaction_id = New-TransactionId
                    old_version = ''
                    new_version = ''
                    root = $paths.Root
                    staging = $paths.Staging
                    rollback = ''
                    state = 'DETECTED'
                    activated = $false
                    confirmed = $false
                    states = @()
                }
            }

            $isUpgrade = [System.IO.Directory]::Exists((Get-ExtendedPath $paths.Root))
            if ($isUpgrade) {
                $oldVersion = Get-Version $paths.Root
                if ([string]::IsNullOrWhiteSpace($oldVersion)) {
                    # A half-removed tree must not consume the only good
                    # rollback copy. Refuse before touching anything.
                    Write-Output 'upgrade_refused=install_incomplete'
                    exit 2
                }
                $journal.old_version = $oldVersion
                $journal.rollback = $paths.Rollback
                Assert-NoReparse $paths.Root
                if (-not (Test-InstallIdentity $paths.Root $stateDir)) {
                    Write-Output 'upgrade_refused=install_identity_invalid'
                    exit 2
                }

                # Legacy runtime data inside the install tree is migrated
                # (copied, hash-verified, journalled) and then moved aside to a
                # preserved sibling directory before payload verification.
                $legacyRelatives = @('app\backend\storage', 'app\backend\bootstrap\cache')
                $legacyFound = @()
                foreach ($relative in $legacyRelatives) {
                    $candidate = [System.IO.Path]::Combine($paths.Root.TrimEnd('\') + '\', $relative)
                    if ([System.IO.Directory]::Exists((Get-ExtendedPath $candidate))) { $legacyFound += $candidate }
                }
                if ($legacyFound.Count -gt 0) {
                    $migrationScript = [System.IO.Path]::Combine($paths.Root.TrimEnd('\') + '\', 'installer\migrate-runtime-data.ps1')
                    if (-not [System.IO.File]::Exists((Get-ExtendedPath $migrationScript))) {
                        Write-Output 'upgrade_refused=legacy_migration_script_missing'
                        exit 2
                    }
                    & $migrationScript -InstallRoot $paths.Root -Execute 2>&1 | ForEach-Object { Write-Output $_ }
                    if ($LASTEXITCODE -ne 0) {
                        Write-Output "upgrade_refused=legacy_migration_failed code=$LASTEXITCODE"
                        exit 2
                    }
                    $legacyHold = @()
                    foreach ($candidate in $legacyFound) {
                        $relative = $candidate.Substring($paths.Root.Length + 1)
                        $target = [System.IO.Path]::Combine(
                            $paths.Parent,
                            'ApplyMate.legacy-runtime.' + [string]$journal.transaction_id + '-' + ($relative -replace '[\\/]', '_')
                        )
                        [System.IO.Directory]::Move((Get-ExtendedPath $candidate), (Get-ExtendedPath $target))
                        $legacyHold += @{ relative = $relative; preserved_at = $target }
                    }
                    if ($null -ne $journal) { $journal.legacy_runtime = $legacyHold }
                }

                if (-not $SkipOldPayloadVerification) {
                    $verification = Invoke-Verifier $paths.Root $verifier
                    if ($verification -ne 0) {
                        Write-Output 'upgrade_refused=old_payload_verification_failed'
                        exit 3
                    }
                }
                $stopCode = Stop-Runtime $paths.Root $stateDir $PythonExe
                if ($stopCode -ne 0) {
                    Write-Output "upgrade_refused=runtime_stop_failed code=$stopCode"
                    exit 2
                }
                if (-not (Close-InstallGui $paths.Root)) {
                    Write-Output 'upgrade_refused=application_running'
                    exit 2
                }
                if (-not (Wait-InstallQuiescent $paths.Root 30)) {
                    $left = @(Get-InstallProcesses $paths.Root)
                    Write-Output ("upgrade_refused=install_processes_running pids=" + (($left | ForEach-Object { $_.Id }) -join ','))
                    exit 2
                }
            }

            $journal = Set-JournalState $journal 'PREFLIGHT_PASSED' "upgrade=$isUpgrade"
            Write-Journal $journalPath $journal

            if ($isUpgrade) {
                $preservedRollback = ''
                if ([System.IO.Directory]::Exists((Get-ExtendedPath $paths.Rollback))) {
                    if (-not $Resume) {
                        $preservedRollback = Move-ToPreservedSibling $paths.Rollback
                        Write-Output "rollback_preserved=$preservedRollback"
                    }
                }
                if (-not [System.IO.Directory]::Exists((Get-ExtendedPath $paths.Rollback))) {
                    $moved = $false
                    $deadline = (Get-Date).AddSeconds(30)
                    while ($true) {
                        try {
                            [System.IO.Directory]::Move((Get-ExtendedPath $paths.Root), (Get-ExtendedPath $paths.Rollback))
                            $moved = $true
                            break
                        } catch {
                            if ((Get-Date) -ge $deadline) { break }
                            Start-Sleep -Milliseconds 500
                        }
                    }
                    if (-not $moved) {
                        # The live root was not touched. Put the previous
                        # rollback back under its original name so a refusal
                        # leaves the recovery layout unchanged.
                        if (-not [string]::IsNullOrWhiteSpace($preservedRollback) -and
                            [System.IO.Directory]::Exists((Get-ExtendedPath $preservedRollback)) -and
                            -not [System.IO.Directory]::Exists((Get-ExtendedPath $paths.Rollback))) {
                            try {
                                [System.IO.Directory]::Move((Get-ExtendedPath $preservedRollback), (Get-ExtendedPath $paths.Rollback))
                                Write-Output "rollback_restored=$($paths.Rollback)"
                            } catch {
                                Write-Output "rollback_restore_failed=preserved=$preservedRollback"
                            }
                        }
                        Write-Output 'upgrade_refused=root_move_failed'
                        exit 2
                    }
                } else {
                    Write-Output "rollback_reused=$($paths.Rollback)"
                }
                $journal = Set-JournalState $journal 'BACKUP_CREATED' $paths.Rollback
                Write-Journal $journalPath $journal
            }

            if (-not $Resume -and [System.IO.Directory]::Exists((Get-ExtendedPath $paths.Staging))) {
                $preservedStaging = Move-ToPreservedSibling $paths.Staging
                Write-Output "staging_preserved=$preservedStaging"
            }
            if (-not [System.IO.Directory]::Exists((Get-ExtendedPath $paths.Staging))) {
                [System.IO.Directory]::CreateDirectory((Get-ExtendedPath $paths.Staging)) | Out-Null
            }
            $journal = Set-JournalState $journal 'STAGING_READY' $paths.Staging
            Write-Journal $journalPath $journal
            [Console]::Out.Write($paths.Staging)
            exit 0
        }

        'Commit' {
            $journal = Read-Journal $journalPath
            if ($null -eq $journal) { Write-Output 'upgrade_refused=no_transaction'; exit 2 }
            if ([string]$journal.state -eq 'COMMITTED') { Write-Output 'upgrade_already_committed'; exit 0 }
            if ([string]$journal.state -ne 'STAGING_READY' -and [string]$journal.state -ne 'PAYLOAD_VERIFIED') {
                Write-Output "upgrade_refused=unexpected_state state=$($journal.state)"
                exit 2
            }
            $staging = if ([string]::IsNullOrWhiteSpace($StagingDir)) { [string]$journal.staging } else { Get-Canonical $StagingDir }
            Assert-NoReparse $staging
            $stagingVerifier = [System.IO.Path]::Combine($staging.TrimEnd('\') + '\', 'installer\verify_payload.ps1')
            $verification = Invoke-Verifier $staging $stagingVerifier
            if ($verification -ne 0) {
                Write-Output 'upgrade_refused=new_payload_verification_failed'
                exit 3
            }
            $journal = Set-JournalState $journal 'PAYLOAD_VERIFIED'
            $journal.new_version = Get-Version $staging
            Write-Journal $journalPath $journal

            $wasUpgrade = [System.IO.Directory]::Exists((Get-ExtendedPath ([string]$journal.rollback)))
            $journal = Set-JournalState $journal 'ACTIVATION_STARTED'
            Write-Journal $journalPath $journal
            try {
                if ([System.IO.Directory]::Exists((Get-ExtendedPath $paths.Root))) {
                    $failed = [System.IO.Path]::Combine($paths.Parent, $FAILED_PREFIX + [string]$journal.transaction_id)
                    [System.IO.Directory]::Move((Get-ExtendedPath $paths.Root), (Get-ExtendedPath $failed))
                    $journal.failed_copy = $failed
                    Write-Journal $journalPath $journal
                }
                [System.IO.Directory]::Move((Get-ExtendedPath $staging), (Get-ExtendedPath $paths.Root))
            } catch {
                $journal = Set-JournalState $journal 'ROLLBACK_STARTED' $_.Exception.GetType().Name
                Write-Journal $journalPath $journal
                if ($wasUpgrade -and [System.IO.Directory]::Exists((Get-ExtendedPath ([string]$journal.rollback)))) {
                    if ([System.IO.Directory]::Exists((Get-ExtendedPath $paths.Root))) {
                        $failed = [System.IO.Path]::Combine($paths.Parent, $FAILED_PREFIX + [string]$journal.transaction_id + '-partial')
                        [System.IO.Directory]::Move((Get-ExtendedPath $paths.Root), (Get-ExtendedPath $failed))
                    }
                    [System.IO.Directory]::Move((Get-ExtendedPath ([string]$journal.rollback)), (Get-ExtendedPath $paths.Root))
                    $journal = Set-JournalState $journal 'ROLLBACK_COMPLETED'
                    Write-Journal $journalPath $journal
                    Write-Output 'upgrade_activation_failed_rollback_completed'
                    exit 4
                }
                $journal = Set-JournalState $journal 'ROLLBACK_FAILED' ("no_rollback_copy: " + $_.Exception.GetType().Name + ": " + $_.Exception.Message)
                Write-Journal $journalPath $journal
                Write-Output 'upgrade_activation_failed_rollback_failed'
                exit 4
            }

            $journal = Set-JournalState $journal 'ACTIVATED'
            Write-Journal $journalPath $journal
            $activatedVerifier = [System.IO.Path]::Combine($paths.Root, 'installer\verify_payload.ps1')
            $activatedVerification = Invoke-Verifier $paths.Root $activatedVerifier
            if ($activatedVerification -ne 0) {
                Write-Output 'upgrade_refused=activated_payload_verification_failed'
                exit 3
            }
            $journal = Set-JournalState $journal 'COMMITTED'
            $journal.activated = $true
            Write-Journal $journalPath $journal
            Write-Output "upgrade_committed version=$($journal.new_version) rollback_retained=$wasUpgrade"
            exit 0
        }

        'Rollback' {
            $journal = Read-Journal $journalPath
            if ($null -eq $journal) { Write-Output 'rollback_no_transaction'; exit 0 }
            if ([string]$journal.state -eq 'ROLLBACK_COMPLETED') { Write-Output 'rollback_already_completed'; exit 0 }
            if ([string]$journal.state -eq 'COMMITTED' -and -not $Resume) {
                Write-Output 'rollback_refuses_committed_transaction'
                exit 2
            }
            if (@('DETECTED', 'PREFLIGHT_PASSED') -contains [string]$journal.state) {
                # Preflight runs before the old tree is renamed. If the root is
                # still present, a rollback must not replace it with a stale
                # rollback sibling left by an earlier completed upgrade.
                $preflightRollback = [string]$journal.rollback
                $rootExists = [System.IO.Directory]::Exists((Get-ExtendedPath $paths.Root))
                $rollbackExists = (-not [string]::IsNullOrWhiteSpace($preflightRollback)) -and
                    [System.IO.Directory]::Exists((Get-ExtendedPath $preflightRollback))
                if ($rootExists -or -not $rollbackExists) {
                    Write-Output 'rollback_noop=backup_not_created'
                    exit 0
                }
            }
            $journal = Set-JournalState $journal 'ROLLBACK_STARTED'
            Write-Journal $journalPath $journal
            $rollback = [string]$journal.rollback
            if ([string]::IsNullOrWhiteSpace($rollback) -or -not [System.IO.Directory]::Exists((Get-ExtendedPath $rollback))) {
                $journal = Set-JournalState $journal 'ROLLBACK_FAILED' 'rollback_copy_missing'
                Write-Journal $journalPath $journal
                Write-Output 'rollback_failed=copy_missing'
                exit 4
            }
            try {
                if ([System.IO.Directory]::Exists((Get-ExtendedPath $paths.Root))) {
                    $failed = [System.IO.Path]::Combine($paths.Parent, $FAILED_PREFIX + [string]$journal.transaction_id + '-rollback')
                    [System.IO.Directory]::Move((Get-ExtendedPath $paths.Root), (Get-ExtendedPath $failed))
                    $journal.failed_copy = $failed
                }
                [System.IO.Directory]::Move((Get-ExtendedPath $rollback), (Get-ExtendedPath $paths.Root))
                $journal = Set-JournalState $journal 'ROLLBACK_COMPLETED'
                Write-Journal $journalPath $journal
                Write-Output 'rollback_completed'
                exit 0
            } catch {
                $journal = Set-JournalState $journal 'ROLLBACK_FAILED' $_.Exception.GetType().Name
                Write-Journal $journalPath $journal
                [Console]::Error.WriteLine($_.Exception.Message)
                Write-Output 'rollback_failed=move_error'
                exit 4
            }
        }

        'Confirm' {
            $journal = Read-Journal $journalPath
            if ($null -eq $journal) { Write-Output 'confirm_no_transaction'; exit 2 }
            if ([string]$journal.state -ne 'COMMITTED') { Write-Output "confirm_refused state=$($journal.state)"; exit 2 }
            $journal.confirmed = $true
            $journal = Set-JournalState $journal 'COMMITTED' 'confirmed'
            Write-Journal $journalPath $journal
            Write-Output 'transaction_confirmed rollback_retained'
            exit 0
        }
    }
} catch {
    Write-Output "upgrade_refused=runtime_error:$($_.Exception.GetType().Name)"
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 2
}
