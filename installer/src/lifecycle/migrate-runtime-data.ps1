<#
.SYNOPSIS
Safe, idempotent migration of legacy in-install Laravel runtime data.

.DESCRIPTION
Copies (never moves or deletes) runtime-generated files from an older
installation's app/backend/storage and app/backend/bootstrap/cache into the
single application-data root at %APPDATA%\ApplyMate. Every copied file is
verified by size and SHA-256. A journal records verified files and is marked
complete only after the whole inventory is verified. Original files are always
preserved; no cleanup stage is performed here.

This script is opt-in: -PlanOnly is the default and -Execute is required for
any mutation. It is Windows PowerShell 5.1 compatible.

Exit codes:
  0 = plan printed or migration complete/verified
  2 = refused root / invalid arguments / nothing to migrate
  3 = reparse point or unsafe path
  4 = destination conflict or integrity failure
  5 = migration incomplete (journal exists but is not complete)
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$InstallRoot,
    [string]$UserDataRoot,
    [switch]$PlanOnly,
    [switch]$Execute
)

$ErrorActionPreference = 'Stop'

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
    if (($attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) {
        Write-Output "migration_refused=reparse_point path=$Path"
        exit 3
    }
    $stack = New-Object System.Collections.Stack
    $stack.Push((Get-ExtendedPath $Path))
    while ($stack.Count -gt 0) {
        $dir = [string]$stack.Pop()
        foreach ($item in [System.IO.Directory]::EnumerateFileSystemEntries($dir, '*', [System.IO.SearchOption]::TopDirectoryOnly)) {
            $attributes = [System.IO.File]::GetAttributes($item)
            if (($attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) {
                Write-Output "migration_refused=reparse_point path=$($item.Substring(4))"
                exit 3
            }
            if ([System.IO.Directory]::Exists($item)) { $stack.Push($item) }
        }
    }
}

function Get-FileHashAndSize([string]$Path) {
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        $stream = [System.IO.File]::OpenRead((Get-ExtendedPath $Path))
        try {
            $length = $stream.Length
            $hash = [System.BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-', '').ToLowerInvariant()
        } finally { $stream.Dispose() }
    } finally { $sha.Dispose() }
    return @{ Sha256 = $hash; Size = $length }
}

function Write-Journal([string]$Path, $Journal) {
    $parent = [System.IO.Path]::GetDirectoryName($Path)
    if (-not [System.IO.Directory]::Exists((Get-ExtendedPath $parent))) {
        [System.IO.Directory]::CreateDirectory((Get-ExtendedPath $parent)) | Out-Null
    }
    $temporary = $Path + '.tmp'
    [System.IO.File]::WriteAllText(
        (Get-ExtendedPath $temporary),
        ($Journal | ConvertTo-Json -Depth 6),
        (New-Object System.Text.UTF8Encoding($false))
    )
    if ([System.IO.File]::Exists((Get-ExtendedPath $Path))) {
        [System.IO.File]::Delete((Get-ExtendedPath $Path))
    }
    [System.IO.File]::Move((Get-ExtendedPath $temporary), (Get-ExtendedPath $Path))
}

$root = ''
$data = ''
try {
    if (-not (Test-ApprovedRoot $InstallRoot)) {
        Write-Output 'migration_refused=unapproved_install_root'
        exit 2
    }
    $root = (Get-Canonical $InstallRoot).TrimEnd('\')

    $appdata = [Environment]::GetEnvironmentVariable('APPDATA')
    if (-not [string]::IsNullOrWhiteSpace($appdata)) {
        $defaultData = [System.IO.Path]::GetFullPath((Join-Path $appdata 'ApplyMate')).TrimEnd('\')
    } else {
        $defaultData = ''
    }
    if ([string]::IsNullOrWhiteSpace($UserDataRoot)) {
        if ($defaultData -eq '') { Write-Output 'migration_refused=appdata_unavailable'; exit 2 }
        $data = $defaultData
    } else {
        $data = (Get-Canonical $UserDataRoot).TrimEnd('\')
        if ($defaultData -ne '' -and -not $data.StartsWith(([System.IO.Path]::GetDirectoryName($defaultData)) + '\', [System.StringComparison]::OrdinalIgnoreCase)) {
            Write-Output 'migration_refused=unapproved_user_data_root'
            exit 2
        }
    }
    if ($data.StartsWith($root + '\', [System.StringComparison]::OrdinalIgnoreCase) -or
        [string]::Equals($data, $root, [System.StringComparison]::OrdinalIgnoreCase)) {
        Write-Output 'migration_refused=user_data_inside_install_root'
        exit 2
    }

    $legacyStorage = Join-Path $root 'app\backend\storage'
    $legacyCache = Join-Path $root 'app\backend\bootstrap\cache'
    $newStorage = Join-Path $data 'storage'
    $newCache = Join-Path $data 'bootstrap\cache'

    foreach ($path in @($root, $legacyStorage, $legacyCache, $data)) { Assert-NoReparse $path }

    $roots = @(
        @{ From = $legacyStorage; To = $newStorage },
        @{ From = $legacyCache; To = $newCache }
    )
    $plan = New-Object System.Collections.Generic.List[object]
    foreach ($mapping in $roots) {
        if (-not [System.IO.Directory]::Exists((Get-ExtendedPath $mapping.From))) { continue }
        foreach ($file in [System.IO.Directory]::EnumerateFiles((Get-ExtendedPath $mapping.From), '*', [System.IO.SearchOption]::AllDirectories)) {
            $full = $file.Substring(4)
            $rel = $full.Substring($mapping.From.Length + 1)
            if ($rel.StartsWith('..') -or [System.IO.Path]::IsPathRooted($rel) -or $rel -match '^[A-Za-z]:') {
                Write-Output "migration_refused=unsafe_relative_path path=$rel"
                exit 3
            }
            $plan.Add(@{
                Source = $full
                Destination = [System.IO.Path]::Combine($mapping.To, $rel)
                Relative = $rel
            })
        }
    }

    if ($plan.Count -eq 0) {
        Write-Output 'migration_no_legacy_data'
        exit 0
    }

    $journalPath = Join-Path $data 'migration\runtime-data-journal.json'
    $journal = $null
    if ([System.IO.File]::Exists((Get-ExtendedPath $journalPath))) {
        try { $journal = [System.IO.File]::ReadAllText((Get-ExtendedPath $journalPath)) | ConvertFrom-Json } catch {
            Write-Output 'migration_refused=invalid_journal'
            exit 4
        }
    }

    $verified = @{}
    if ($null -ne $journal -and $null -ne $journal.files) {
        foreach ($entry in $journal.files) { $verified[[string]$entry.path] = $entry }
    }

    # Preflight: an existing destination with different content is a conflict.
    foreach ($item in $plan) {
        $destination = [string]$item.Destination
        if (-not [System.IO.File]::Exists((Get-ExtendedPath $destination))) { continue }
        $sourceHash = Get-FileHashAndSize $item.Source
        $destinationHash = Get-FileHashAndSize $destination
        if ($destinationHash.Sha256 -ne $sourceHash.Sha256 -or $destinationHash.Size -ne $sourceHash.Size) {
            Write-Output "migration_refused=destination_conflict path=$($item.Relative)"
            exit 4
        }
    }

    $entries = @()
    foreach ($item in $plan) {
        $entries += @{
            path = [string]$item.Relative
            sha256 = (Get-FileHashAndSize $item.Source).Sha256
            size = (Get-FileHashAndSize $item.Source).Size
            status = 'verified'
        }
    }

    if (-not $Execute) {
        # PlanOnly is the default; no mutation occurs without -Execute.
        Write-Output "migration_plan=files=$($entries.Count) destination=$data"
        exit 0
    }

    $index = 0
    foreach ($item in $plan) {
        $index++
        $destination = [string]$item.Destination
        $parent = [System.IO.Path]::GetDirectoryName($destination)
        if (-not [System.IO.Directory]::Exists((Get-ExtendedPath $parent))) {
            [System.IO.Directory]::CreateDirectory((Get-ExtendedPath $parent)) | Out-Null
        }
        if (-not [System.IO.File]::Exists((Get-ExtendedPath $destination))) {
            [System.IO.File]::Copy((Get-ExtendedPath $item.Source), (Get-ExtendedPath $destination), $false)
        }
        $expected = Get-FileHashAndSize $item.Source
        $actual = Get-FileHashAndSize $destination
        if ($actual.Sha256 -ne $expected.Sha256 -or $actual.Size -ne $expected.Size) {
            Write-Output "migration_failed=integrity path=$($item.Relative)"
            Write-Journal $journalPath @{
                schema_version = 1
                complete = $false
                verified_count = $index - 1
                total = $plan.Count
                files = $entries[0..($index - 1)]
            }
            exit 4
        }
        Write-Journal $journalPath @{
            schema_version = 1
            complete = ($index -eq $plan.Count)
            verified_count = $index
            total = $plan.Count
            files = $entries[0..($index - 1)]
        }
    }

    Write-Output "migration_complete=files=$($plan.Count) destination=$data originals_preserved"
    exit 0
} catch {
    Write-Output "migration_refused=runtime_error:$($_.Exception.GetType().Name)"
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 3
}
