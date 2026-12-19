<#
.SYNOPSIS
Creates one new ApplyMate Super Admin account on this PC (packaged Windows install).

.DESCRIPTION
Run this script in a normal PowerShell window as the SAME Windows user that runs
ApplyMate on this PC. Windows administrator rights are NOT required.

The ApplyMate desktop app must already be open and logged in (or at least
running its local services) so the bundled local MariaDB is listening. This
script does not start, stop, or modify the installed application files.

It talks only to the local ApplyMate database (127.0.0.1, port from
%APPDATA%\ApplyMate\runtime-state\pids.json), reads the per-install APP_KEY
through the bundled DPAPI-protected secret helper, and runs the shipped
`applymate:create-admin --super-admin` command. The password is entered hidden
and passed to the child process only through an environment variable; it is
never placed in command-line arguments or written to disk.

.PARAMETER Check
Only validate the installation, runtime state, and command availability; do
not prompt for credentials and do not create any account.

.EXAMPLE
powershell -NoProfile -ExecutionPolicy Bypass -File .\create-super-admin.ps1

.EXAMPLE
powershell -NoProfile -ExecutionPolicy Bypass -File .\create-super-admin.ps1 -Check
#>
[CmdletBinding()]
param(
    [string]$InstallRoot = '',
    [string]$UserDataRoot = '',
    [string]$Name = '',
    [string]$Email = '',
    [switch]$Check
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Convert-SecureToPlain {
    param([System.Security.SecureString]$Secure)
    $bstr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($Secure)
    try {
        return [Runtime.InteropServices.Marshal]::PtrToStringBSTR($bstr)
    } finally {
        [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)
    }
}

$exitCode = 1
try {
    if ([string]::IsNullOrWhiteSpace($InstallRoot)) {
        $InstallRoot = Join-Path $env:LOCALAPPDATA 'Programs\ApplyMate'
    }
    if ([string]::IsNullOrWhiteSpace($UserDataRoot)) {
        $UserDataRoot = Join-Path $env:APPDATA 'ApplyMate'
    }
    $InstallRoot = [System.IO.Path]::GetFullPath($InstallRoot)
    $UserDataRoot = [System.IO.Path]::GetFullPath($UserDataRoot)
    $state = Join-Path $UserDataRoot 'runtime-state'
    $php = Join-Path $InstallRoot 'runtime\php\php.exe'
    $backend = Join-Path $InstallRoot 'app\backend'
    $artisan = Join-Path $backend 'artisan'
    $secretScript = Join-Path $InstallRoot 'installer\provision_worker_hmac_secret.ps1'

    foreach ($item in @($php, $artisan, $secretScript)) {
        if (-not (Test-Path -LiteralPath $item -PathType Leaf)) {
            throw "ApplyMate install file missing: $item"
        }
    }

    $pidsPath = Join-Path $state 'pids.json'
    if (-not (Test-Path -LiteralPath $pidsPath -PathType Leaf)) {
        throw "ApplyMate is not running (missing $pidsPath). Open ApplyMate first, keep it open, then run this script again."
    }
    $pids = Get-Content -LiteralPath $pidsPath -Raw | ConvertFrom-Json
    if ($null -eq $pids.PSObject.Properties['mariadb_port']) {
        throw "ApplyMate database port was not found in $pidsPath. Open ApplyMate once, then run this script again."
    }
    $port = [int]$pids.mariadb_port
    if ($port -lt 3307 -or $port -gt 3317) {
        throw "Unexpected ApplyMate database port: $port"
    }

    $tcp = New-Object System.Net.Sockets.TcpClient
    try {
        $wait = $tcp.BeginConnect('127.0.0.1', $port, $null, $null)
        if (-not $wait.AsyncWaitHandle.WaitOne(2000) -or -not $tcp.Connected) {
            throw "ApplyMate local database is not listening on 127.0.0.1:$port. Open ApplyMate, keep it running, then try again."
        }
        $tcp.EndConnect($wait)
    } finally {
        $tcp.Close()
    }

    if (-not $Check) {
        if ([string]::IsNullOrWhiteSpace($Name)) {
            $Name = (Read-Host 'Super Admin display name').Trim()
        }
        if ([string]::IsNullOrWhiteSpace($Email)) {
            $Email = (Read-Host 'Super Admin email address').Trim()
        }
        if ([string]::IsNullOrWhiteSpace($Name) -or [string]::IsNullOrWhiteSpace($Email)) {
            throw 'Name and email address are required.'
        }
        $first = Read-Host 'Super Admin password (input hidden)' -AsSecureString
        $second = Read-Host 'Confirm password (input hidden)' -AsSecureString
        $plainFirst = Convert-SecureToPlain $first
        $plainSecond = Convert-SecureToPlain $second
        try {
            if ($plainFirst -cne $plainSecond) {
                throw 'Passwords do not match. No account was created.'
            }
            if ([string]::IsNullOrWhiteSpace($plainFirst)) {
                throw 'Password is required.'
            }
            $env:APPLYMATE_ADMIN_PASSWORD = $plainFirst
        } finally {
            $plainFirst = $null
            $plainSecond = $null
        }
    }

    $env:APPLYMATE_INSTALL_ROOT = $InstallRoot
    $env:APPLYMATE_USER_DATA_ROOT = $UserDataRoot
    $env:APPLYMATE_STATE_DIR = $state
    $env:LARAVEL_STORAGE_PATH = Join-Path $UserDataRoot 'storage'
    $env:VIEW_COMPILED_PATH = Join-Path $UserDataRoot 'storage\framework\views'
    $cache = Join-Path $UserDataRoot 'bootstrap\cache'
    $env:APP_CONFIG_CACHE = Join-Path $cache 'config.php'
    $env:APP_SERVICES_CACHE = Join-Path $cache 'services.php'
    $env:APP_PACKAGES_CACHE = Join-Path $cache 'packages.php'
    $env:APP_ROUTES_CACHE = Join-Path $cache 'routes-v7.php'
    $env:APP_EVENTS_CACHE = Join-Path $cache 'events.php'

    $appKey = (& powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $secretScript -StateDir $state -Action Ensure -Kind app_key | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($appKey)) {
        throw 'Could not read the per-install ApplyMate application key for this Windows user.'
    }
    $env:APP_KEY = $appKey
    $appKey = $null
    $env:APP_ENV = 'testing'
    $env:DB_CONNECTION = 'mysql'
    $env:DB_HOST = '127.0.0.1'
    $env:DB_PORT = [string]$port
    $env:DB_DATABASE = 'applymate'
    $env:DB_USERNAME = 'root'
    $env:DB_PASSWORD = ''

    $extDir = Join-Path $InstallRoot 'runtime\php\ext'
    $phpArgs = @('-d', 'opcache.enable_cli=0', '-d', "extension_dir=$extDir")
    foreach ($extension in @('fileinfo', 'mbstring', 'openssl', 'pdo_mysql', 'zip', 'sodium')) {
        $phpArgs += @('-d', "extension=$extension")
    }
    $phpArgs += @(
        '-d', 'upload_max_filesize=10M',
        '-d', 'post_max_size=12M',
        '-d', 'memory_limit=256M',
        '-d', 'max_execution_time=120',
        '-d', 'max_input_time=120'
    )

    Push-Location $backend
    try {
        if ($Check) {
            & $php @phpArgs artisan applymate:create-admin --help
            $exitCode = $LASTEXITCODE
            if ($exitCode -eq 0) {
                Write-Host 'READY: ApplyMate runtime is reachable and the create-admin command is available.'
            }
        } else {
            Write-Host 'Creating one new ApplyMate Super Admin account in the local database on this PC...'
            & $php @phpArgs artisan applymate:create-admin "--name=$Name" "--email=$Email" --super-admin
            $exitCode = $LASTEXITCODE
            if ($exitCode -eq 0) {
                Write-Host 'Done. You can now log in to ApplyMate on this PC with the new Super Admin account.'
            } else {
                Write-Host "Command failed with exit code $exitCode. No existing account was modified."
            }
        }
    } finally {
        Pop-Location
    }
} catch {
    Write-Host ("ERROR: " + $_.Exception.Message)
    $exitCode = 1
} finally {
    Remove-Item Env:APPLYMATE_ADMIN_PASSWORD -ErrorAction SilentlyContinue
    Remove-Item Env:APP_KEY -ErrorAction SilentlyContinue
}
exit $exitCode
