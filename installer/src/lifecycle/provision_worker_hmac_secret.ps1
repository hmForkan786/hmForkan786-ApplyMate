<#
.SYNOPSIS
First-boot provisioning of the distinct WORKER_HMAC_SECRET for the offline
Laravel <-> Python extraction bridge.

.DESCRIPTION
Generates a 32-byte CSPRNG secret, encodes it canonically as URL-safe base64,
protects it with Windows DPAPI CurrentUser scope, and persists it under the
per-installation runtime-state secrets directory with a current-user-only DACL.
Existing records are read and preserved, never rotated. The secret is emitted
on stdout only; it is never written to .env, argv, logs or reports. Fail closed.
#>
[CmdletBinding()]
param(
    [string]$StateDir = '',
    [ValidateSet('Ensure', 'Read')][string]$Action = 'Ensure',
    [ValidateSet('worker_hmac_secret', 'app_key')][string]$Kind = 'worker_hmac_secret'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Security

$fixedError = 'worker_hmac_secret_unavailable'
$magic = 'APPLYRM-SECRET' + "`n"
if ([string]::IsNullOrWhiteSpace($StateDir)) {
    $appdata = $env:APPDATA
    if ([string]::IsNullOrWhiteSpace($appdata)) { Write-Error $fixedError; exit 2 }
    $StateDir = Join-Path $appdata 'ApplyMate\runtime-state'
}

$installPath = Join-Path $StateDir 'install.id'
if (-not (Test-Path -LiteralPath $installPath -PathType Leaf)) { Write-Error $fixedError; exit 2 }
$installId = ''
foreach ($line in (Get-Content -LiteralPath $installPath)) {
    if ($line -like 'install_id=*') {
        $candidate = $line.Substring('install_id='.Length).Trim()
        if ($candidate -match '^[0-9a-f]{16}$') { $installId = $candidate; break }
    }
}
if ($installId -eq '') { Write-Error $fixedError; exit 2 }

$secretsDir = Join-Path $StateDir 'secrets'
$secretPath = Join-Path $secretsDir ($Kind + '.v1.bin')

function Convert-ToUrlSafe([byte[]]$Bytes) {
    $text = [Convert]::ToBase64String($Bytes)
    return $text.TrimEnd('=').Replace('+', '-').Replace('/', '_')
}

function Convert-FromUrlSafe([string]$Text) {
    if ($Text -notmatch '^[A-Za-z0-9_-]{43}$') { throw $fixedError }
    $normalized = $Text.Replace('-', '+').Replace('_', '/') + '=='
    return [Convert]::FromBase64String($normalized)
}

function Test-SecretFormat([string]$Value) {
    if ($Kind -eq 'app_key') {
        # Laravel canonical form: base64: + 43 unpadded base64 chars.
        return $Value -match '^base64:[A-Za-z0-9+/]{43}$'
    }
    return $Value -match '^[A-Za-z0-9_-]{43}$'
}

function New-Secret([byte[]]$Bytes) {
    if ($Kind -eq 'app_key') {
        return 'base64:' + [Convert]::ToBase64String($Bytes).TrimEnd('=')
    }
    return Convert-ToUrlSafe $Bytes
}

function Protect-Secret([byte[]]$Plaintext) {
    return [System.Security.Cryptography.ProtectedData]::Protect(
        $Plaintext, $null, [System.Security.Cryptography.DataProtectionScope]::CurrentUser)
}

function Unprotect-Secret([byte[]]$Ciphertext) {
    return [System.Security.Cryptography.ProtectedData]::Unprotect(
        $Ciphertext, $null, [System.Security.Cryptography.DataProtectionScope]::CurrentUser)
}

function Build-Envelope([byte[]]$Ciphertext) {
    $header = $magic + "v=1`nkind=$Kind`nalg=dpapi-currentuser`ninstall_id=$installId`nrevision=1`n--PAYLOAD--`n"
    return [byte[]]([System.Text.Encoding]::ASCII.GetBytes($header) + $Ciphertext)
}

function Read-Envelope([byte[]]$Envelope) {
    $text = [System.Text.Encoding]::ASCII.GetString($Envelope)
    $marker = "`n--PAYLOAD--`n"
    $index = $text.IndexOf($marker)
    if ($index -lt 0) { throw $fixedError }
    $header = $text.Substring(0, $index)
    $expected = $magic + "v=1`nkind=$Kind`nalg=dpapi-currentuser`ninstall_id=$installId`nrevision=1"
    if ($header -cne $expected) { throw $fixedError }
    $start = $index + $marker.Length
    return $Envelope[$start..($Envelope.Length - 1)]
}

try {
    if (Test-Path -LiteralPath $secretPath -PathType Leaf) {
        $stored = [System.IO.File]::ReadAllBytes($secretPath)
        $payload = Read-Envelope $stored
        $plaintext = Unprotect-Secret $payload
        $secret = [System.Text.Encoding]::ASCII.GetString($plaintext)
        if (-not (Test-SecretFormat $secret)) { throw $fixedError }
        Write-Output $secret
        exit 0
    }
    if ($Action -eq 'Read') { Write-Error $fixedError; exit 2 }

    if (-not (Test-Path -LiteralPath $secretsDir -PathType Container)) {
        New-Item -ItemType Directory -Path $secretsDir -Force | Out-Null
    }
    $bytes = New-Object byte[] 32
    $rng = [System.Security.Cryptography.RandomNumberGenerator]::Create()
    try { $rng.GetBytes($bytes) } finally { $rng.Dispose() }
    $secret = New-Secret $bytes
    if (-not (Test-SecretFormat $secret)) { throw $fixedError }
    $ciphertext = Protect-Secret ([System.Text.Encoding]::ASCII.GetBytes($secret))
    $envelope = Build-Envelope $ciphertext

    $tempPath = Join-Path $secretsDir ($Kind + '.v1.bin.tmp')
    [System.IO.File]::WriteAllBytes($tempPath, $envelope)
    $identity = [System.Security.Principal.WindowsIdentity]::GetCurrent().Name
    & icacls $tempPath /inheritance:r /grant "${identity}:F" | Out-Null
    if ($LASTEXITCODE -ne 0) { throw $fixedError }
    Move-Item -LiteralPath $tempPath -Destination $secretPath -Force
    & icacls $secretsDir /inheritance:r /grant "${identity}:F" | Out-Null
    if ($LASTEXITCODE -ne 0) { throw $fixedError }

    Write-Output $secret
    exit 0
} catch {
    Write-Error $fixedError
    exit 2
}

