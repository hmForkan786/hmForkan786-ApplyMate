<#
.SYNOPSIS
Bounded, manifest-driven cleanup of an ApplyMate per-user installation.

.DESCRIPTION
Removes only files listed in the installed payload manifest after full
reconciliation, then removes only empty validated application directories.
Unknown or modified files are preserved and cleanup is refused before any
deletion when reconciliation fails. Reparse points anywhere in the tree cause
a refusal. The only production root accepted is
%LOCALAPPDATA%\Programs\ApplyMate. %APPDATA%\ApplyMate (user data) is never in
scope.

The payload manifest is an integrity inventory only. It is not signed or
cryptographically authenticated, so it cannot prove authenticity against a
local attacker who can rewrite both payload and manifest; this is a documented
limitation, not a claim of trust.

Exit codes:
  0 = complete cleanup (installation root removed)
  2 = runtime still running or could not be stopped (nothing deleted)
  3 = refused installation-root identity (nothing deleted)
  4 = inventory/identity/reparse refusal or unreadable payload (nothing deleted)
  5 = partial cleanup (some files or directories remain)
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$InstallRoot,
    [switch]$PlanOnly,
    # The NSIS uninstaller uses -Fast. It validates the approved root and
    # refuses reparse points, then removes the dedicated app-owned tree
    # directly. It does not hash or reconcile the payload manifest, because
    # runtime-generated files (notably Python __pycache__) are expected and
    # must not block an uninstall. The strict manifest path remains available
    # for tests and diagnostic callers that omit -Fast.
    [switch]$Fast
)

$ErrorActionPreference = 'Stop'
$script:ExitCode = 4

function Get-ExtendedPath([string]$Path) {
    if ($Path.StartsWith('\\?\')) { return $Path }
    return '\\?\' + $Path
}

function Get-CanonicalPath([string]$Path) {
    if ([string]::IsNullOrWhiteSpace($Path)) { throw 'empty path' }
    if ($Path.IndexOf([char]0) -ge 0) { throw 'nul in path' }
    return [System.IO.Path]::GetFullPath($Path)
}

function Get-ApprovedInstallRoot {
    $local = [Environment]::GetEnvironmentVariable('LOCALAPPDATA')
    if ([string]::IsNullOrWhiteSpace($local)) {
        $local = [Environment]::GetFolderPath('LocalApplicationData')
    }
    if ([string]::IsNullOrWhiteSpace($local)) { throw 'LOCALAPPDATA unavailable' }
    return [System.IO.Path]::GetFullPath((Join-Path $local 'Programs\ApplyMate')).TrimEnd('\')
}

function Test-ApprovedInstallRoot([string]$Candidate) {
    if ([string]::IsNullOrWhiteSpace($Candidate)) { return $false }
    if (-not [System.IO.Path]::IsPathRooted($Candidate)) { return $false }
    $raw = $Candidate.Replace('/', '\')
    if ($raw -match '^[A-Za-z]:(?!\\)') { return $false }
    foreach ($segment in $raw.Split('\')) {
        if ($segment -eq '..') { return $false }
    }
    try { $full = Get-CanonicalPath $Candidate } catch { return $false }
    if ($full -match '^[A-Za-z]:\\?$') { return $false }
    if ($full.StartsWith('\\')) { return $false }
    $trimmed = $full.TrimEnd('\')
    $approved = Get-ApprovedInstallRoot
    return [string]::Equals($trimmed, $approved, [System.StringComparison]::OrdinalIgnoreCase)
}

function Normalize-ManifestPath([string]$Path) {
    if ([string]::IsNullOrWhiteSpace($Path)) { return $null }
    $p = $Path.Replace('/', '\')
    if ($p.StartsWith('\') -or $p.EndsWith('\')) { return $null }
    if ([System.IO.Path]::IsPathRooted($p)) { return $null }
    if ($p -match '^[A-Za-z]:') { return $null }
    foreach ($segment in $p.Split('\')) {
        if ($segment -eq '' -or $segment -eq '.' -or $segment -eq '..') { return $null }
        if ($segment -match '[\. ]$') { return $null }
        foreach ($invalid in [System.IO.Path]::GetInvalidFileNameChars()) {
            if ($segment.IndexOf($invalid) -ge 0) { return $null }
        }
    }
    return $p
}

function Get-PayloadTree([string]$Root) {
    $extendedRoot = Get-ExtendedPath $Root
    $rootPrefix = $Root.TrimEnd('\') + '\'
    if ($Root -match '^[A-Za-z]:$') { $rootPrefix = $Root + '\' }
    $files = New-Object System.Collections.Generic.List[string]
    $directories = New-Object System.Collections.Generic.List[string]
    $stack = New-Object System.Collections.Stack
    $stack.Push(@{ Path = $extendedRoot; Relative = '' })
    while ($stack.Count -gt 0) {
        $current = $stack.Pop()
        $currentDir = [string]$current.Path
        $currentRel = [string]$current.Relative
        foreach ($file in [System.IO.Directory]::EnumerateFiles($currentDir, '*', [System.IO.SearchOption]::TopDirectoryOnly)) {
            $name = [System.IO.Path]::GetFileName($file)
            $rel = $name
            if ($currentRel -ne '') { $rel = $currentRel + '\' + $name }
            $full = [System.IO.Path]::GetFullPath([System.IO.Path]::Combine($Root, $rel))
            if (-not $full.StartsWith($rootPrefix, [System.StringComparison]::OrdinalIgnoreCase)) { throw "path_escape:$rel" }
            $attributes = [System.IO.File]::GetAttributes($file)
            if (($attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) { throw "reparse_point:$rel" }
            $files.Add($rel)
        }
        foreach ($sub in [System.IO.Directory]::EnumerateDirectories($currentDir, '*', [System.IO.SearchOption]::TopDirectoryOnly)) {
            $name = [System.IO.Path]::GetFileName($sub)
            $rel = $name
            if ($currentRel -ne '') { $rel = $currentRel + '\' + $name }
            $full = [System.IO.Path]::GetFullPath([System.IO.Path]::Combine($Root, $rel))
            if (-not $full.StartsWith($rootPrefix, [System.StringComparison]::OrdinalIgnoreCase)) { throw "path_escape:$rel" }
            $attributes = [System.IO.File]::GetAttributes($sub)
            if (($attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) { throw "reparse_point:$rel" }
            $directories.Add($rel)
            $stack.Push(@{ Path = $sub; Relative = $rel })
        }
    }
    return @{ Files = $files; Directories = $directories }
}

function Invoke-Cleanup([string]$Root, [switch]$PlanOnly) {
    $extendedRoot = Get-ExtendedPath $Root
    if (-not [System.IO.Directory]::Exists($extendedRoot)) {
        Write-Output 'cleanup_refused=install_root_missing'
        $script:ExitCode = 4
        return
    }
    $rootAttributes = [System.IO.File]::GetAttributes($extendedRoot)
    if (($rootAttributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) {
        Write-Output 'cleanup_refused=root_reparse_point'
        $script:ExitCode = 4
        return
    }

    $manifestPath = [System.IO.Path]::Combine($Root.TrimEnd('\') + '\', 'payload-manifest.json')
    $extendedManifest = Get-ExtendedPath $manifestPath
    if (-not [System.IO.File]::Exists($extendedManifest)) {
        Write-Output 'cleanup_refused=manifest_missing'
        $script:ExitCode = 4
        return
    }
    try {
        $manifest = [System.IO.File]::ReadAllText($extendedManifest) | ConvertFrom-Json
    } catch {
        Write-Output 'cleanup_refused=manifest_invalid_json'
        $script:ExitCode = 4
        return
    }
    if ($null -eq $manifest -or $manifest.schema_version -ne 1 -or $null -eq $manifest.files) {
        Write-Output 'cleanup_refused=manifest_invalid_schema'
        $script:ExitCode = 4
        return
    }
    $entries = @($manifest.files)

    $expected = @{}
    foreach ($entry in $entries) {
        $rel = Normalize-ManifestPath ([string]$entry.path)
        if ($null -eq $rel) { Write-Output "cleanup_refused=invalid_manifest_path:$($entry.path)"; $script:ExitCode = 4; return }
        if ($expected.ContainsKey($rel)) { Write-Output "cleanup_refused=duplicate_manifest_path:$rel"; $script:ExitCode = 4; return }
        $hash = [string]$entry.sha256
        if ($hash -notmatch '^[0-9a-fA-F]{64}$') { Write-Output "cleanup_refused=invalid_manifest_hash:$rel"; $script:ExitCode = 4; return }
        try { $size = [long]$entry.size } catch { Write-Output "cleanup_refused=invalid_manifest_size:$rel"; $script:ExitCode = 4; return }
        if ($size -lt 0) { Write-Output "cleanup_refused=invalid_manifest_size:$rel"; $script:ExitCode = 4; return }
        $expected[$rel] = @{ Sha256 = $hash.ToLowerInvariant(); Size = $size }
    }

    $tree = Get-PayloadTree $Root
    $actualFiles = $tree.Files
    $actualDirectories = $tree.Directories
    $allowedExtras = @('payload-manifest.json', 'Uninstall.exe')
    $errors = New-Object System.Collections.Generic.List[string]
    $unknownDirectories = New-Object System.Collections.Generic.List[string]

    foreach ($rel in $expected.Keys) {
        if (-not $actualFiles.Contains($rel)) { $errors.Add("missing:$rel") }
    }
    foreach ($rel in $actualFiles) {
        if ($expected.ContainsKey($rel)) { continue }
        if ($allowedExtras -contains $rel) { continue }
        $errors.Add("unknown_file:$rel")
    }

    $expectedDirectories = @{}
    foreach ($rel in $expected.Keys) {
        $parent = [System.IO.Path]::GetDirectoryName($rel)
        while (-not [string]::IsNullOrEmpty($parent)) {
            $expectedDirectories[$parent] = $true
            $parent = [System.IO.Path]::GetDirectoryName($parent)
        }
    }
    foreach ($dir in $actualDirectories) {
        if (-not $expectedDirectories.ContainsKey($dir)) { $unknownDirectories.Add($dir) }
    }

    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        foreach ($rel in $expected.Keys) {
            if (-not $actualFiles.Contains($rel)) { continue }
            $target = Get-ExtendedPath ([System.IO.Path]::Combine($Root.TrimEnd('\') + '\', $rel))
            $stream = [System.IO.File]::OpenRead($target)
            try {
                $length = $stream.Length
                $actual = [System.BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-', '').ToLowerInvariant()
            } finally {
                $stream.Dispose()
            }
            if ($actual -ne $expected[$rel].Sha256) { $errors.Add("hash_mismatch:$rel") }
            elseif ($length -ne $expected[$rel].Size) { $errors.Add("size_mismatch:$rel") }
        }
    } finally {
        $sha.Dispose()
    }

    if ($errors.Count -gt 0) {
        foreach ($item in $errors) { Write-Output "inventory_error=$item" }
        Write-Output "cleanup_refused=inventory_reconciliation_failed errors=$($errors.Count)"
        $script:ExitCode = 4
        return
    }

    foreach ($dir in $unknownDirectories) { Write-Output "unknown_directory_preserved=$dir" }

    if ($PlanOnly) {
        Write-Output "plan=verified_files=$($expected.Count) unknown_directories=$($unknownDirectories.Count)"
        $script:ExitCode = 0
        return
    }

    foreach ($rel in ($expected.Keys | Sort-Object)) {
        try {
            [System.IO.File]::Delete((Get-ExtendedPath ([System.IO.Path]::Combine($Root.TrimEnd('\') + '\', $rel))))
        } catch {
            Write-Output "delete_failed=$rel"
        }
    }

    $sortedDirectories = $actualDirectories | Sort-Object @{ Expression = { ($_ -split '\\').Count } } -Descending
    foreach ($dir in $sortedDirectories) {
        # Unknown directories are preserved, never deleted.
        if (-not $expectedDirectories.ContainsKey($dir)) { continue }
        $extendedDir = Get-ExtendedPath ([System.IO.Path]::Combine($Root.TrimEnd('\') + '\', $dir))
        if (-not [System.IO.Directory]::Exists($extendedDir)) { continue }
        $children = @([System.IO.Directory]::EnumerateFileSystemEntries($extendedDir, '*', [System.IO.SearchOption]::TopDirectoryOnly))
        if ($children.Count -eq 0) {
            try { [System.IO.Directory]::Delete($extendedDir, $false) } catch { Write-Output "directory_delete_failed=$dir" }
        }
    }

    $remaining = @([System.IO.Directory]::EnumerateFileSystemEntries($extendedRoot, '*', [System.IO.SearchOption]::TopDirectoryOnly))
    $onlyAllowedExtras = $true
    foreach ($item in $remaining) {
        $name = [System.IO.Path]::GetFileName($item)
        if ($name -ne 'payload-manifest.json' -and $name -ne 'Uninstall.exe') { $onlyAllowedExtras = $false }
    }
    if ($onlyAllowedExtras) {
        foreach ($item in $remaining) {
            try { [System.IO.File]::Delete($item) } catch { Write-Output "delete_failed=$([System.IO.Path]::GetFileName($item))" }
        }
        $remaining = @([System.IO.Directory]::EnumerateFileSystemEntries($extendedRoot, '*', [System.IO.SearchOption]::TopDirectoryOnly))
        if ($remaining.Count -eq 0) {
            try { [System.IO.Directory]::Delete($extendedRoot, $false) } catch { Write-Output 'root_delete_failed' }
        }
    }

    # When cleanup runs under the NSIS uninstaller, Uninstall.exe is locked
    # by the running host process and cannot be deleted yet. If it is the
    # sole remainder, payload cleanup is complete: NSIS removes the
    # executable (and then-empty root) itself after this script returns.
    $onlyUninstallerRemains = $false
    if ([System.IO.Directory]::Exists($extendedRoot)) {
        $finalEntries = @([System.IO.Directory]::EnumerateFileSystemEntries($extendedRoot, '*', [System.IO.SearchOption]::TopDirectoryOnly))
        if ($finalEntries.Count -eq 1 -and [System.IO.Path]::GetFileName($finalEntries[0]) -eq 'Uninstall.exe') {
            $onlyUninstallerRemains = $true
        }
    }

    if (-not [System.IO.Directory]::Exists($extendedRoot)) {
        Write-Output 'cleanup_result=complete'
        $script:ExitCode = 0
    } elseif ($onlyUninstallerRemains) {
        Write-Output 'cleanup_result=complete_pending_self_removal'
        $script:ExitCode = 0
    } else {
        $finalRemaining = @([System.IO.Directory]::EnumerateFileSystemEntries($extendedRoot, '*', [System.IO.SearchOption]::TopDirectoryOnly))
        Write-Output "cleanup_result=partial remaining_entries=$($finalRemaining.Count)"
        $script:ExitCode = 5
    }
}

function Test-IsReparsePoint([string]$Path) {
    $attributes = [System.IO.File]::GetAttributes($Path)
    return (($attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0)
}

function Test-LooksLikeApplyMate([string]$Root) {
    $rootPrefix = $Root.TrimEnd('\') + '\'
    foreach ($name in @('version.txt', 'payload-manifest.json', 'ApplyMate.exe', 'Uninstall.exe', 'installer')) {
        $candidate = Get-ExtendedPath ([System.IO.Path]::Combine($rootPrefix, $name))
        if ([System.IO.File]::Exists($candidate)) { return $true }
        if ([System.IO.Directory]::Exists($candidate)) { return $true }
    }
    return $false
}

function Get-RunningInstallProcesses([string]$Root) {
    $running = New-Object System.Collections.Generic.List[object]
    $seen = @{}
    $rootPrefix = $Root.TrimEnd('\') + '\'
    foreach ($info in @(Get-CimInstance Win32_Process -ErrorAction SilentlyContinue)) {
        $exe = [string]$info.ExecutablePath
        if ([string]::IsNullOrWhiteSpace($exe)) { continue }
        if (-not $exe.StartsWith($rootPrefix, [System.StringComparison]::OrdinalIgnoreCase)) { continue }
        # The NSIS host copies itself to a temp directory, but never treat a
        # root-level uninstaller as an application runtime process.
        if ([System.IO.Path]::GetFileName($exe) -ieq 'Uninstall.exe') { continue }
        $procId = [int]$info.ProcessId
        if ($seen.ContainsKey($procId)) { continue }
        $seen[$procId] = $true
        $running.Add([pscustomobject]@{ Id = $procId; Name = [string]$info.Name; Path = $exe })
    }
    return $running
}

function Stop-ApplyMateRuntime([string]$Root) {
    $script:RuntimeStopFailed = $false
    $running = @(Get-RunningInstallProcesses $Root)
    if ($running.Count -eq 0) { return }

    $python = Join-Path $Root 'runtime\python\python.exe'
    $orchestrator = Join-Path $Root 'app\worker\runtime_orchestrator.py'
    $appData = [Environment]::GetEnvironmentVariable('APPDATA')
    if (-not ((Test-Path -LiteralPath $python -PathType Leaf) -and
        (Test-Path -LiteralPath $orchestrator -PathType Leaf) -and
        -not [string]::IsNullOrWhiteSpace($appData))) {
        Write-Output ("cleanup_refused=runtime_running pids=" + (($running | ForEach-Object { $_.Id }) -join ','))
        $script:RuntimeStopFailed = $true
        return
    }

    $userDataRoot = Join-Path $appData 'ApplyMate'
    Write-Output 'cleanup_stopping_runtime'
    $lines = & $python $orchestrator stop --install-root $Root --user-data-root $userDataRoot 2>&1
    $code = $LASTEXITCODE
    foreach ($line in $lines) { Write-Output ([string]$line) }
    if ($code -ne 0) {
        Write-Output "cleanup_refused=runtime_stop_failed code=$code"
        $script:RuntimeStopFailed = $true
        return
    }

    # Wait for processes owned by the runtime to finish exiting.
    $deadline = (Get-Date).AddSeconds(8)
    while ((Get-Date) -lt $deadline) {
        if (@(Get-RunningInstallProcesses $Root).Count -eq 0) { return }
        Start-Sleep -Milliseconds 500
    }

    # The desktop shell and its launcher can still be winding down. Ask the
    # shell window to close, then wait until every process under the approved
    # root is gone. Never terminate by image name or port.
    $remaining = @(Get-RunningInstallProcesses $Root)
    foreach ($item in $remaining) {
        $process = Get-Process -Id $item.Id -ErrorAction SilentlyContinue
        if ($null -ne $process -and $process.MainWindowHandle -ne 0) {
            [void]$process.CloseMainWindow()
        }
    }
    $deadline = (Get-Date).AddSeconds(20)
    while ((Get-Date) -lt $deadline) {
        $remaining = @(Get-RunningInstallProcesses $Root)
        if ($remaining.Count -eq 0) { return }
        Start-Sleep -Milliseconds 500
    }
    Write-Output ("cleanup_refused=runtime_stop_incomplete pids=" + (($remaining | ForEach-Object { $_.Id }) -join ','))
    $script:RuntimeStopFailed = $true
}

function Invoke-FastCleanup([string]$Root, [switch]$PlanOnly) {
    $extendedRoot = Get-ExtendedPath $Root
    if (-not [System.IO.Directory]::Exists($extendedRoot)) {
        Write-Output 'cleanup_result=already_absent'
        $script:ExitCode = 0
        return
    }
    if (Test-IsReparsePoint $extendedRoot) {
        Write-Output 'cleanup_refused=root_reparse_point'
        $script:ExitCode = 4
        return
    }
    if (-not (Test-LooksLikeApplyMate $Root)) {
        Write-Output 'cleanup_refused=not_an_applymate_install'
        $script:ExitCode = 4
        return
    }
    try {
        # Get-PayloadTree already walks the tree without following reparse
        # points and refuses any reparse point before deletion begins.
        $tree = Get-PayloadTree $Root
    } catch {
        Write-Output ('cleanup_refused=' + $_.Exception.Message)
        $script:ExitCode = 4
        return
    }

    if ($PlanOnly) {
        Write-Output ("plan=files={0} directories={1}" -f $tree.Files.Count, $tree.Directories.Count)
        $script:ExitCode = 0
        return
    }

    $rootPrefix = $Root.TrimEnd('\') + '\'
    foreach ($rel in $tree.Files) {
        $target = Get-ExtendedPath ([System.IO.Path]::Combine($rootPrefix, $rel))
        try {
            [System.IO.File]::SetAttributes($target, [System.IO.FileAttributes]::Normal)
            [System.IO.File]::Delete($target)
        } catch {
            Write-Output "delete_failed=$rel"
        }
    }

    $sortedDirectories = $tree.Directories | Sort-Object @{ Expression = { ($_ -split '\\').Count } } -Descending
    foreach ($dir in $sortedDirectories) {
        $extendedDir = Get-ExtendedPath ([System.IO.Path]::Combine($rootPrefix, $dir))
        if (-not [System.IO.Directory]::Exists($extendedDir)) { continue }
        try {
            [System.IO.File]::SetAttributes($extendedDir, [System.IO.FileAttributes]::Directory)
            [System.IO.Directory]::Delete($extendedDir, $false)
        } catch {
            Write-Output "directory_delete_failed=$dir"
        }
    }

    try { [System.IO.Directory]::Delete($extendedRoot, $false) } catch { }

    if (-not [System.IO.Directory]::Exists($extendedRoot)) {
        Write-Output 'cleanup_result=complete'
        $script:ExitCode = 0
        return
    }

    # A running NSIS uninstaller host can hold Uninstall.exe open. If it is
    # the sole remainder, NSIS removes it (and the then-empty root) after this
    # script returns, exactly as in the strict path.
    $finalEntries = @([System.IO.Directory]::EnumerateFileSystemEntries($extendedRoot, '*', [System.IO.SearchOption]::TopDirectoryOnly))
    if ($finalEntries.Count -eq 1 -and [System.IO.Path]::GetFileName($finalEntries[0]) -eq 'Uninstall.exe') {
        Write-Output 'cleanup_result=complete_pending_self_removal'
        $script:ExitCode = 0
        return
    }
    Write-Output ("cleanup_result=partial remaining_entries={0}" -f $finalEntries.Count)
    $script:ExitCode = 5
}

try {
    if (-not (Test-ApprovedInstallRoot $InstallRoot)) {
        Write-Output 'cleanup_refused=unapproved_install_root'
        exit 3
    }
    $root = (Get-CanonicalPath $InstallRoot).TrimEnd('\')

    $appData = [Environment]::GetEnvironmentVariable('APPDATA')
    if (-not [string]::IsNullOrWhiteSpace($appData)) {
        $appDataRoot = [System.IO.Path]::GetFullPath($appData).TrimEnd('\')
        if ([string]::Equals($root, $appDataRoot, [System.StringComparison]::OrdinalIgnoreCase) -or
            $root.StartsWith($appDataRoot + '\', [System.StringComparison]::OrdinalIgnoreCase)) {
            Write-Output 'cleanup_refused=user_data_root'
            exit 3
        }
    }

    if (-not $PlanOnly) {
        Stop-ApplyMateRuntime $root
        if ($script:RuntimeStopFailed) {
            exit 2
        }
    }

    if ($Fast) {
        Invoke-FastCleanup -Root $root -PlanOnly:$PlanOnly
    } else {
        Invoke-Cleanup -Root $root -PlanOnly:$PlanOnly
    }
} catch {
    Write-Output "cleanup_refused=runtime_error:$($_.Exception.GetType().Name)"
    [Console]::Error.WriteLine($_.Exception.Message)
    $script:ExitCode = 4
}
exit $script:ExitCode
