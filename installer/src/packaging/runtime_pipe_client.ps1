<#
.SYNOPSIS
Authenticated Runtime Manager named-pipe client (diagnostic/qualification tool).

.DESCRIPTION
Implements the existing APPLYRM2 framed protocol exactly as
runtime-manager/src/pipe_control.rs does: a token-authenticated hello on one
connection, then the action request on a second connection with the returned
session and a fresh nonce. Secrets (control token, session) are read from the
state directory and never printed.

Exit codes:
  0 = server returned OK
  1 = transport or protocol failure (connect/read/parse)
  2 = invalid state directory (install id / control token unavailable)
  3 = server returned an error response (code preserved in JSON output)
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$StateDir,
    [ValidateSet('hello', 'ping', 'status', 'health', 'logs', 'preflight', 'start', 'stop')]
    [string]$Command = 'status',
    [int]$ConnectTimeoutSeconds = 10,
    [int]$ResponseTimeoutSeconds = 120,
    [string]$ResultPath = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Emit-Result([hashtable]$Result, [int]$ExitCode) {
    $json = $Result | ConvertTo-Json -Depth 6
    Write-Output $json
    if (-not [string]::IsNullOrWhiteSpace($ResultPath)) {
        $json | Set-Content -LiteralPath $ResultPath -Encoding UTF8
    }
    exit $ExitCode
}

function New-Nonce {
    $bytes = New-Object byte[] 16
    $rng = New-Object System.Security.Cryptography.RNGCryptoServiceProvider
    try { $rng.GetBytes($bytes) } finally { $rng.Dispose() }
    return (($bytes | ForEach-Object { $_.ToString('x2') }) -join '')
}

function Read-Frame($Stream) {
    $header = New-Object byte[] 4
    $offset = 0
    while ($offset -lt 4) {
        $read = $Stream.Read($header, $offset, 4 - $offset)
        if ($read -le 0) { throw 'pipe closed while reading frame header' }
        $offset += $read
    }
    $length = [BitConverter]::ToUInt32($header, 0)
    if ($length -lt 12 -or $length -gt 4096) { throw "invalid frame length $length" }
    $buffer = New-Object byte[] $length
    $offset = 0
    while ($offset -lt $length) {
        $read = $Stream.Read($buffer, $offset, $length - $offset)
        if ($read -le 0) { throw 'pipe closed while reading frame payload' }
        $offset += $read
    }
    return [System.Text.Encoding]::UTF8.GetString($buffer)
}

function Send-Frame($Stream, [string]$Payload) {
    $bytes = [System.Text.Encoding]::UTF8.GetBytes($Payload)
    $frame = New-Object byte[] (4 + $bytes.Length)
    [BitConverter]::GetBytes([uint32]$bytes.Length).CopyTo($frame, 0)
    $bytes.CopyTo($frame, 4)
    $Stream.Write($frame, 0, $frame.Length)
    $Stream.Flush()
}

function Parse-Response([string]$Text) {
    [string[]]$lines = $Text.TrimEnd("`n") -split "`n"
    if ($lines.Count -ne 5 -or $lines[0] -ne 'APPLYRM2-RESP') { throw 'invalid response envelope' }
    $parsed = @{}
    foreach ($line in $lines[1..4]) {
        if ($line.Length -lt 2 -or $line[1] -ne ':') { throw 'invalid response field' }
        $parsed[$line.Substring(0, 1)] = $line.Substring(2)
    }
    return @{
        ok = ($parsed['S'] -eq 'OK')
        code = [string]$parsed['C']
        message = [string]$parsed['M']
        data = [string]$parsed['D']
    }
}

$installId = ''
$token = ''
try {
    $installFile = Join-Path $StateDir 'install.id'
    $tokenFile = Join-Path $StateDir 'control.token'
    foreach ($line in Get-Content -LiteralPath $installFile) {
        if ($line.StartsWith('install_id=')) { $installId = $line.Substring(11).Trim() }
    }
    foreach ($line in Get-Content -LiteralPath $tokenFile) {
        if ($line.StartsWith('token_hex=')) { $token = $line.Substring(10).Trim() }
    }
} catch {
    Emit-Result @{ ok = $false; code = 'STATE_UNREADABLE'; error = $_.Exception.GetType().Name } 2
}
if ($installId -notmatch '^[0-9a-f]{16}$' -or $token -notmatch '^[0-9a-f]{64}$') {
    Emit-Result @{ ok = $false; code = 'STATE_INVALID'; error = 'install id or control token unavailable' } 2
}

$pipeName = "ApplyMate.RuntimeManager.$installId"
$session = $null
try {
    foreach ($step in @('hello', 'action')) {
        $client = New-Object System.IO.Pipes.NamedPipeClientStream('.', $pipeName, [System.IO.Pipes.PipeDirection]::InOut, [System.IO.Pipes.PipeOptions]::None)
        try {
            $client.Connect($ConnectTimeoutSeconds * 1000)
            if ($step -eq 'hello') {
                $payload = "APPLYRM2`nT:$token`nC:hello`nN:$(New-Nonce)`nO:0`nL:8`n"
            } else {
                $payload = "APPLYRM2`nT:$token`nS:$session`nC:$Command`nN:$(New-Nonce)`nO:0`nL:8`n"
            }
            Send-Frame $client $payload
            $response = Parse-Response (Read-Frame $client)
        } finally {
            $client.Dispose()
        }

        if ($step -eq 'hello') {
            if (-not $response.ok -or $response.code -ne 'OK') {
                Emit-Result @{ ok = $false; code = $response.code; message = $response.message; command = $Command } 3
            }
            if ($response.data -notmatch '"session_hex":"([0-9a-f]{32})"') {
                Emit-Result @{ ok = $false; code = 'SESSION_INVALID'; command = $Command } 1
            }
            $session = $Matches[1]
        } else {
            $result = @{
                ok = [bool]$response.ok
                code = [string]$response.code
                message = [string]$response.message
                command = $Command
                data_length = ([string]$response.data).Length
            }
            if ($Command -in @('status', 'health') -and $response.data) {
                $result.data = [string]$response.data
            }
            Emit-Result $result $(if ($response.ok) { 0 } else { 3 })
        }
    }
} catch {
    Emit-Result @{ ok = $false; code = 'TRANSPORT_ERROR'; error = $_.Exception.GetType().Name; command = $Command } 1
}
