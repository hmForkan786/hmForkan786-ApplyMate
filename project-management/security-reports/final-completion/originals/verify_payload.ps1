param(
    [Parameter(Mandatory = $true)][string]$InstallDir
)

# Long-path-safe integrity verification. Windows paths beyond MAX_PATH are
# written correctly by NSIS but cannot be read through legacy path APIs, so
# every access here uses the extended-length form through .NET.
$ErrorActionPreference = 'Stop'
$root = [System.IO.Path]::GetFullPath($InstallDir).TrimEnd('\')
$extended = { param([string]$Path) if ($Path.StartsWith('\\?\')) { $Path } else { '\\?\' + $Path } }

$manifestPath = Join-Path $root 'payload-manifest.json'
if (-not [System.IO.File]::Exists((& $extended $manifestPath))) {
    Write-Error "payload manifest missing: $manifestPath"
    exit 2
}

try {
    $manifest = [System.IO.File]::ReadAllText((& $extended $manifestPath)) | ConvertFrom-Json
} catch {
    Write-Error 'payload manifest is not valid JSON'
    exit 2
}

if ($manifest.schema_version -ne 1) {
    Write-Error 'unsupported payload manifest schema'
    exit 2
}

$sha = [System.Security.Cryptography.SHA256]::Create()
try {
    $expected = @{}
    $entryIndex = 0
    foreach ($entry in $manifest.files) {
        $entryIndex++
        $rel = $entry.path -replace '/', '\'
        $expected[$rel] = $entry.sha256
        $target = & $extended (Join-Path $root $rel)
        if (-not [System.IO.File]::Exists($target)) {
            Write-Error "missing payload file: $rel (entry $entryIndex)"
            exit 1
        }
        $stream = [System.IO.File]::OpenRead($target)
        try { $actual = [System.BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-', '').ToLowerInvariant() }
        finally { $stream.Dispose() }
        if ($actual -ne $entry.sha256.ToLowerInvariant()) {
            Write-Error "hash mismatch: $rel (entry $entryIndex)"
            exit 1
        }
        if ((New-Object System.IO.FileInfo $target).Length -ne [long]$entry.size) {
            Write-Error "size mismatch: $rel"
            exit 1
        }
    }

    $options = [System.IO.EnumerationOptions]::new()
    $options.RecurseSubdirectories = $true
    $options.AttributesToSkip = [System.IO.FileAttributes]::ReparsePoint
    foreach ($file in [System.IO.Directory]::EnumerateFiles((& $extended $root), '*', $options)) {
        $rel = $file.Substring(($root.Length + 1))
        if ($rel -eq 'payload-manifest.json' -or $rel -eq 'Uninstall.exe') { continue }
        if (-not $expected.ContainsKey($rel)) {
            Write-Error "unmanifested file: $rel"
            exit 1
        }
    }
} finally {
    $sha.Dispose()
}

Write-Output "payload verification OK: $($manifest.file_count) files"
exit 0
