param(
    [Parameter(Mandatory = $true)][string]$InstallDir
)

# Long-path-safe integrity verification for Windows PowerShell 5.1 (.NET Framework 4.8).
# Windows paths beyond MAX_PATH are written correctly by NSIS but cannot be read
# through legacy path APIs, so every filesystem access uses the extended-length
# form through .NET Framework APIs that exist in 4.8.
#
# Exit-code contract (unchanged):
#   0 = payload verified
#   1 = payload verification failure (missing file, hash/size mismatch,
#       unmanifested file, reparse point, unreadable payload)
#   2 = manifest missing, unreadable, invalid JSON, or invalid manifest content
$ErrorActionPreference = 'Stop'

function Fail([int]$Code, [string]$Message) {
    [Console]::Error.WriteLine($Message)
    exit $Code
}

function Get-ExtendedPath([string]$Path) {
    if ($Path.StartsWith('\\?\')) { return $Path }
    return '\\?\' + $Path
}

$root = [System.IO.Path]::GetFullPath($InstallDir).TrimEnd('\')
if ([string]::IsNullOrWhiteSpace($root)) {
    Fail 2 'invalid install directory'
}
$rootForCombine = $root
if ($root -match '^[A-Za-z]:$') {
    $rootForCombine = $root + '\'
}
$rootPrefix = $rootForCombine
$extendedRoot = Get-ExtendedPath $root

if (-not [System.IO.Directory]::Exists($extendedRoot)) {
    Fail 2 "install directory missing: $root"
}
$rootAttributes = [System.IO.File]::GetAttributes($extendedRoot)
if (($rootAttributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) {
    Fail 2 "install root is a reparse point: $root"
}

$manifestPath = [System.IO.Path]::Combine($rootForCombine, 'payload-manifest.json')
$extendedManifest = Get-ExtendedPath $manifestPath
if (-not [System.IO.File]::Exists($extendedManifest)) {
    Fail 2 "payload manifest missing: $manifestPath"
}

try {
    $manifest = [System.IO.File]::ReadAllText($extendedManifest) | ConvertFrom-Json
} catch {
    Fail 2 'payload manifest is not valid JSON'
}

if ($null -eq $manifest -or $manifest.schema_version -ne 1) {
    Fail 2 'unsupported payload manifest schema'
}
if ($null -eq $manifest.files) {
    Fail 2 'payload manifest has no files list'
}
$entries = @($manifest.files)
if ($null -ne $manifest.file_count) {
    try { $declaredCount = [long]$manifest.file_count } catch { Fail 2 'invalid manifest file_count' }
    if ($declaredCount -ne $entries.Count) {
        Fail 2 'payload manifest file_count does not match entries'
    }
}

function Normalize-ManifestPath([string]$Path) {
    if ([string]::IsNullOrWhiteSpace($Path)) { return $null }
    $p = $Path.Replace('/', '\')
    if ($p.StartsWith('\') -or $p.EndsWith('\')) { return $null }
    if ([System.IO.Path]::IsPathRooted($p)) { return $null }
    if ($p -match '^[A-Za-z]:') { return $null }
    $segments = $p.Split('\')
    foreach ($segment in $segments) {
        if ($segment -eq '' -or $segment -eq '.' -or $segment -eq '..') { return $null }
        if ($segment -match '[\. ]$') { return $null }
        foreach ($invalid in [System.IO.Path]::GetInvalidFileNameChars()) {
            if ($segment.IndexOf($invalid) -ge 0) { return $null }
        }
    }
    return $p
}

$expected = @{}
foreach ($entry in $entries) {
    $rel = Normalize-ManifestPath ([string]$entry.path)
    if ($null -eq $rel) {
        Fail 2 "invalid manifest path: $($entry.path)"
    }
    if ($expected.ContainsKey($rel)) {
        Fail 2 "duplicate manifest path: $rel"
    }
    $hash = [string]$entry.sha256
    if ($hash -notmatch '^[0-9a-fA-F]{64}$') {
        Fail 2 "invalid manifest hash: $rel"
    }
    if ($null -eq $entry.size) {
        Fail 2 "invalid manifest size: $rel"
    }
    try { $size = [long]$entry.size } catch { Fail 2 "invalid manifest size: $rel" }
    if ($size -lt 0) {
        Fail 2 "invalid manifest size: $rel"
    }
    $full = [System.IO.Path]::GetFullPath([System.IO.Path]::Combine($rootForCombine, $rel))
    if (-not $full.StartsWith($rootPrefix, [System.StringComparison]::OrdinalIgnoreCase)) {
        Fail 2 "manifest path escapes install root: $rel"
    }
    $expected[$rel] = @{ Sha256 = $hash.ToLowerInvariant(); Size = $size }
}

$sha = [System.Security.Cryptography.SHA256]::Create()
try {
    foreach ($rel in $expected.Keys) {
        $entry = $expected[$rel]
        $target = Get-ExtendedPath ([System.IO.Path]::Combine($rootForCombine, $rel))
        if (-not [System.IO.File]::Exists($target)) {
            Fail 1 "missing payload file: $rel"
        }
        $attributes = [System.IO.File]::GetAttributes($target)
        if (($attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) {
            Fail 1 "reparse point in payload: $rel"
        }
        $stream = [System.IO.File]::OpenRead($target)
        try {
            $length = $stream.Length
            $actual = [System.BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-', '').ToLowerInvariant()
        } finally {
            $stream.Dispose()
        }
        if ($actual -ne $entry.Sha256) {
            Fail 1 "hash mismatch: $rel"
        }
        if ($length -ne $entry.Size) {
            Fail 1 "size mismatch: $rel"
        }
    }
} finally {
    $sha.Dispose()
}

# Walk the installed tree without following reparse points and without any
# .NET Core-only enumeration API. Hidden and system entries are included, as
# they were by the previous AttributesToSkip=ReparsePoint contract.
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
        $attributes = [System.IO.File]::GetAttributes($file)
        if (($attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) {
            Fail 1 "reparse point in payload: $rel"
        }
        if ($rel -eq 'payload-manifest.json' -or $rel -eq 'Uninstall.exe') { continue }
        if (-not $expected.ContainsKey($rel)) {
            Fail 1 "unmanifested file: $rel"
        }
    }

    foreach ($sub in [System.IO.Directory]::EnumerateDirectories($currentDir, '*', [System.IO.SearchOption]::TopDirectoryOnly)) {
        $name = [System.IO.Path]::GetFileName($sub)
        $rel = $name
        if ($currentRel -ne '') { $rel = $currentRel + '\' + $name }
        $attributes = [System.IO.File]::GetAttributes($sub)
        if (($attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) {
            Fail 1 "reparse point in payload: $rel"
        }
        $stack.Push(@{ Path = $sub; Relative = $rel })
    }
}

Write-Output "payload verification OK: $($expected.Count) files"
exit 0
