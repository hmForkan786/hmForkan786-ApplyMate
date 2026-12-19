<#
.SYNOPSIS
Bounded extended-length cleanup of an ApplyMate program installation.

.DESCRIPTION
Removes only the exact verified installation root after NSIS has run. Uses
Windows extended-length paths so deeply nested payload files are removed.
User data lives outside the program root and is never touched. Refuses protected
and unrelated roots. Reports any remaining file instead of claiming success.
#>
[CmdletBinding()]
param([Parameter(Mandatory = $true)][string]$InstallRoot)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$root = [System.IO.Path]::GetFullPath($InstallRoot).TrimEnd('\')
$lower = $root.ToLowerInvariant()
$protected = @(
    "$env:APPDATA\applymate",
    'c:\program files\applymate',
    "$env:LOCALAPPDATA\applymate-acceptance\r16-isolated",
    "$env:LOCALAPPDATA\applymate-acceptance\p5-1-isolated",
    "$env:LOCALAPPDATA\applymate-acceptance\p7-installer-isolated",
    "$env:LOCALAPPDATA\applymate-acceptance\p7-upgrade-isolated"
)
foreach ($item in $protected) {
    if ($lower -eq $item.ToLowerInvariant().TrimEnd('\')) {
        Write-Error "refused_protected_root"
        exit 3
    }
}
$localLower = $env:LOCALAPPDATA.ToLowerInvariant()
$allowedInstall = $lower.StartsWith("$localLower\programs\applymate")
$allowedAcceptance = $lower.StartsWith("$localLower\applymate-acceptance\p7-1-")
if ((-not $allowedInstall) -and (-not $allowedAcceptance)) {
    Write-Error "refused_unexpected_root"
    exit 3
}

function Remove-Tree([string]$Path) {
    if (-not [System.IO.Directory]::Exists($Path)) { return }
    $extended = '\\?\' + $Path
    [System.IO.Directory]::Delete($extended, $true)
}

try {
    Remove-Tree $root
} catch {
    Write-Error "cleanup_failed: $($_.Exception.GetType().Name)"
    exit 4
}

if ([System.IO.Directory]::Exists($root)) {
    $remaining = @(Get-ChildItem -LiteralPath $root -Recurse -File -Force -ErrorAction SilentlyContinue)
    if ($remaining.Count -gt 0) {
        Write-Output "remaining_files=$($remaining.Count)"
        Write-Output "first_remaining=$($remaining[0].FullName)"
        exit 5
    }
}
Write-Output "program_root_removed=$root"
exit 0
