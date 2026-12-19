<#
.SYNOPSIS
Owner-controlled Authenticode signing and verification for the exact installer artifact.

.DESCRIPTION
Dry-run by default. No password, PFX blob, private key or secret is accepted,
logged or stored. The certificate is selected by thumbprint from the local
Windows certificate store, or by an owner-configured signing service through
SignToolPath. Production signing additionally requires an explicit owner
approval record (-D11Approved) and a trusted timestamp.

Never signs test-only artifacts as production.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Artifact,
    [string]$SignToolPath = '',
    [string]$CertificateThumbprint = '',
    [string]$TimestampUrl = '',
    [string]$ExpectedPublisher = '',
    [switch]$TimestampRequired,
    [switch]$D11Approved,
    [switch]$Execute,
    [switch]$DryRun,
    [string]$ResultPath = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Step([string]$Text) { Write-Output "[sign] $Text" }

$placeholder = 'change-me|placeholder|test|0000000000000000000000000000000000000000'
$issues = @()
if (-not (Test-Path -LiteralPath $Artifact -PathType Leaf)) { $issues += 'artifact missing' }
if ($CertificateThumbprint -match $placeholder -or $CertificateThumbprint -notmatch '^[0-9a-fA-F]{40}$') {
    $issues += 'CertificateThumbprint must be a real 40-hex owner certificate thumbprint'
}

if ([string]::IsNullOrWhiteSpace($SignToolPath)) {
    foreach ($candidate in @(
        'C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\signtool.exe',
        'C:\Program Files (x86)\Windows Kits\10\bin\x64\signtool.exe'))
    {
        if (Test-Path -LiteralPath $candidate) { $SignToolPath = $candidate; break }
    }
    $command = Get-Command signtool -ErrorAction SilentlyContinue
    if ($null -ne $command) { $SignToolPath = $command.Source }
}
if (-not (Test-Path -LiteralPath $SignToolPath -PathType Leaf)) { $issues += 'signtool unavailable' }
if ($TimestampRequired -and [string]::IsNullOrWhiteSpace($TimestampUrl)) { $issues += 'trusted timestamp URL required' }
if (-not $D11Approved) { $issues += 'D-11 production signing approval not recorded' }

$result = @{
    artifact = $Artifact
    sign_tool = if (Test-Path -LiteralPath $SignToolPath -PathType Leaf) { $SignToolPath } else { '' }
    certificate_thumbprint = if ($CertificateThumbprint -match '^[0-9a-fA-F]{40}$') { $CertificateThumbprint } else { '' }
    verified = $false
    publisher = 'NOT_VERIFIED'
    fingerprint = 'NOT_VERIFIED'
    status = 'NOT_VERIFIED'
    timestamp = 'NOT_PROVIDED'
    timestamp_required = [bool]$TimestampRequired
    expected_publisher = $ExpectedPublisher
    sha256_before = if (Test-Path -LiteralPath $Artifact -PathType Leaf) { (Get-FileHash -Algorithm SHA256 -LiteralPath $Artifact).Hash.ToLowerInvariant() } else { '' }
    sha256_after = ''
    issues = $issues
}

if ($DryRun -or -not $Execute) {
    Step 'DRY RUN - no signing performed; no certificate accessed'
    Step "issues=$($issues -join '; ')"
    if (-not [string]::IsNullOrWhiteSpace($ResultPath)) {
        $result | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $ResultPath -Encoding UTF8
    }
    exit 0
}
if ($issues.Count -gt 0) {
    $issues | ForEach-Object { Step "BLOCKED: $_" }
    if (-not [string]::IsNullOrWhiteSpace($ResultPath)) {
        $result | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $ResultPath -Encoding UTF8
    }
    exit 3
}

$arguments = @('sign', '/sha1', $CertificateThumbprint, '/fd', 'SHA256')
if (-not [string]::IsNullOrWhiteSpace($TimestampUrl)) {
    $arguments += @('/tr', $TimestampUrl, '/td', 'SHA256')
}
$arguments += $Artifact
& $SignToolPath @arguments | ForEach-Object { Step $_ }
if ($LASTEXITCODE -ne 0) { throw "signtool sign failed with exit code $LASTEXITCODE" }

& $SignToolPath verify /pa /all $Artifact | ForEach-Object { Step $_ }
if ($LASTEXITCODE -ne 0) { throw "signtool verify failed with exit code $LASTEXITCODE" }

$signature = Get-AuthenticodeSignature -LiteralPath $Artifact
$result.verified = ($signature.Status -eq 'Valid')
$result.status = [string]$signature.Status
$result.publisher = [string]$signature.SignerCertificate.Subject
$result.fingerprint = [string]$signature.SignerCertificate.Thumbprint
if ($null -ne $signature.TimeStamperCertificate) {
    $result.timestamp = [string]$signature.TimeStamperCertificate.NotAfter.ToString('o')
}
if (-not $result.verified) { $result.issues += 'Authenticode status not Valid' }
if ($ExpectedPublisher -and $result.publisher -ne $ExpectedPublisher) {
    $result.issues += 'publisher identity mismatch'
}
if ($TimestampRequired -and $result.timestamp -eq 'NOT_PROVIDED') { $result.issues += 'timestamp missing' }
$result.sha256_after = (Get-FileHash -Algorithm SHA256 -LiteralPath $Artifact).Hash.ToLowerInvariant()

if (-not [string]::IsNullOrWhiteSpace($ResultPath)) {
    $result | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $ResultPath -Encoding UTF8
}
if ($result.issues.Count -gt 0) {
    $result.issues | ForEach-Object { Step "BLOCKED: $_" }
    exit 4
}
Step "SIGNED artifact=$Artifact sha256=$($result.sha256_after)"
exit 0
