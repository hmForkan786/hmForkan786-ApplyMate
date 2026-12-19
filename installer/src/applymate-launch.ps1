param(
    [string]$InstallRoot = $PSScriptRoot,
    [string]$UserDataRoot = '',
    [string]$StateDir = '',
    # Acceptance/test mode: both mutable roots are mandatory, must be absolute,
    # must satisfy the directory contract and must not resolve to real
    # %APPDATA%\ApplyMate. Production continues to default to APPDATA.
    [switch]$AcceptanceMode,
    # Test-only: start services and return without launching the desktop shell.
    [switch]$NoShell
)

$ErrorActionPreference = 'Stop'

if (-not ('ApplyMate.NativePath' -as [type])) {
    Add-Type -Namespace ApplyMate -Name NativePath -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("kernel32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode, SetLastError = true)]
public static extern System.IntPtr CreateFileW(string lpFileName, uint dwDesiredAccess, uint dwShareMode, System.IntPtr lpSecurityAttributes, uint dwCreationDisposition, uint dwFlagsAndAttributes, System.IntPtr hTemplateFile);
[System.Runtime.InteropServices.DllImport("kernel32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode, SetLastError = true)]
public static extern uint GetFinalPathNameByHandleW(System.IntPtr hFile, System.Text.StringBuilder lpszFilePath, uint cchFilePath, uint dwFlags);
[System.Runtime.InteropServices.DllImport("kernel32.dll", SetLastError = true)]
public static extern bool CloseHandle(System.IntPtr hObject);
'@
}

function Resolve-CanonicalPath([string]$Value) {
    # Resolve the real final path, not just one literal reparse-point hop.
    # GetFinalPathNameByHandleW also expands 8.3 aliases and resolves nested
    # junctions, so an acceptance root cannot be smuggled into the real
    # %APPDATA%\ApplyMate tree one link at a time.
    if ([string]::IsNullOrWhiteSpace($Value)) { return '' }
    $full = [System.IO.Path]::GetFullPath($Value)
    $remaining = New-Object System.Collections.Generic.List[string]
    $probe = $full
    while (-not (Test-Path -LiteralPath $probe)) {
        $parent = [System.IO.Path]::GetDirectoryName($probe)
        if ([string]::IsNullOrWhiteSpace($parent) -or $parent -eq $probe) { break }
        $remaining.Insert(0, [System.IO.Path]::GetFileName($probe))
        $probe = $parent
    }
    if (Test-Path -LiteralPath $probe) {
        $handle = [ApplyMate.NativePath]::CreateFileW(
            $probe, 0x80, 7, [IntPtr]::Zero, 3, 0x02000000, [IntPtr]::Zero)
        if ($handle -ne [IntPtr]::Zero -and $handle -ne [IntPtr](-1)) {
            try {
                $buffer = New-Object System.Text.StringBuilder 32768
                $length = [ApplyMate.NativePath]::GetFinalPathNameByHandleW(
                    $handle, $buffer, [uint32]$buffer.Capacity, 0)
                if ($length -gt 0) {
                    $resolved = $buffer.ToString()
                    if ($resolved.StartsWith('\\?\UNC\')) {
                        $resolved = '\\' + $resolved.Substring(8)
                    } elseif ($resolved.StartsWith('\\?\')) {
                        $resolved = $resolved.Substring(4)
                    }
                    foreach ($part in $remaining) {
                        $resolved = [System.IO.Path]::Combine($resolved, $part)
                    }
                    $full = $resolved
                }
            } finally {
                [void][ApplyMate.NativePath]::CloseHandle($handle)
            }
        }
    }
    return [System.IO.Path]::GetFullPath($full).TrimEnd('\')
}

function Test-PathWithin([string]$Child, [string]$Parent) {
    $c = $Child.TrimEnd('\')
    $p = $Parent.TrimEnd('\')
    return $c.Equals($p, [System.StringComparison]::OrdinalIgnoreCase) -or
        $c.StartsWith($p + '\', [System.StringComparison]::OrdinalIgnoreCase)
}

function Fail-Acceptance([string]$Code) {
    [Console]::Error.WriteLine($Code)
    exit 2
}

# Explicit parameters win. The environment variable remains the supported
# override for existing lifecycle wrappers. APPDATA is the production default.
$userSource = if (-not [string]::IsNullOrWhiteSpace($UserDataRoot)) {
    $UserDataRoot
} elseif (-not [string]::IsNullOrWhiteSpace($env:APPLYMATE_USER_DATA_ROOT)) {
    $env:APPLYMATE_USER_DATA_ROOT
} else {
    Join-Path $env:APPDATA 'ApplyMate'
}

$stateSource = if (-not [string]::IsNullOrWhiteSpace($StateDir)) {
    $StateDir
} elseif (-not [string]::IsNullOrWhiteSpace($env:APPLYMATE_STATE_DIR)) {
    $env:APPLYMATE_STATE_DIR
} else {
    Join-Path $userSource 'runtime-state'
}

if (-not [System.IO.Path]::IsPathRooted($InstallRoot)) {
    if ($AcceptanceMode) { Fail-Acceptance 'applymate_acceptance_install_root_relative' }
    $InstallRoot = Join-Path $PWD $InstallRoot
}
if ($AcceptanceMode) {
    if ([string]::IsNullOrWhiteSpace($UserDataRoot)) { Fail-Acceptance 'applymate_acceptance_user_data_root_missing' }
    if ([string]::IsNullOrWhiteSpace($StateDir)) { Fail-Acceptance 'applymate_acceptance_state_dir_missing' }
    if (-not [System.IO.Path]::IsPathRooted($UserDataRoot)) { Fail-Acceptance 'applymate_acceptance_user_data_root_relative' }
    if (-not [System.IO.Path]::IsPathRooted($StateDir)) { Fail-Acceptance 'applymate_acceptance_state_dir_relative' }
}

$root = Resolve-CanonicalPath $InstallRoot
$userData = Resolve-CanonicalPath $userSource
$state = Resolve-CanonicalPath $stateSource
$realUserData = Resolve-CanonicalPath (Join-Path $env:APPDATA 'ApplyMate')

if ([string]::IsNullOrWhiteSpace($root) -or [string]::IsNullOrWhiteSpace($userData) -or [string]::IsNullOrWhiteSpace($state)) {
    Fail-Acceptance 'applymate_root_missing'
}
if (Test-PathWithin $userData $root) { Fail-Acceptance 'applymate_user_data_inside_install_root' }
if (Test-PathWithin $root $userData) { Fail-Acceptance 'applymate_install_root_inside_user_data' }
if (-not (Test-PathWithin $state $userData)) { Fail-Acceptance 'applymate_state_dir_outside_user_data' }

if ($AcceptanceMode) {
    # Fail closed if the isolated run would write anywhere in the real
    # acceptance-state tree, directly or through an enclosing path.
    if (Test-PathWithin $userData $realUserData) { Fail-Acceptance 'applymate_acceptance_real_user_data_root' }
    if (Test-PathWithin $realUserData $userData) { Fail-Acceptance 'applymate_acceptance_user_data_encloses_real_root' }
    if (Test-PathWithin $state $realUserData) { Fail-Acceptance 'applymate_acceptance_state_dir_real_user_data' }
}

$python = Join-Path $root 'runtime\python\python.exe'
$orchestrator = Join-Path $root 'app\worker\runtime_orchestrator.py'
if (-not (Test-Path -LiteralPath $python -PathType Leaf)) { Fail-Acceptance 'applymate_python_missing' }
if (-not (Test-Path -LiteralPath $orchestrator -PathType Leaf)) { Fail-Acceptance 'applymate_orchestrator_missing' }

$log = Join-Path $state 'launcher.log'
New-Item -ItemType Directory -Path (Split-Path $log) -Force | Out-Null

# Immediate startup feedback: the orchestrator below runs for tens of seconds
# before the shell window exists. A small splash is shown meanwhile, driven by
# startup-status.json, and is closed as soon as the orchestrator returns.
function Start-StartupSplash([string]$ReadyFile, [string]$StatusFile) {
    $splash = {
        param($readyFile, $statusFile)
        Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase
        $xaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        Width="460" Height="170" WindowStyle="None" AllowsTransparency="True"
        Background="#0F172A" WindowStartupLocation="CenterScreen"
        ShowInTaskbar="False" ResizeMode="NoResize" Topmost="True">
  <Border CornerRadius="12" BorderBrush="#1E293B" BorderThickness="1" Padding="28">
    <StackPanel>
      <TextBlock Text="ApplyMate" FontSize="24" FontWeight="Bold" Foreground="White"/>
      <TextBlock x:Name="PhaseText" Text="Starting ApplyMate…" FontSize="14" Foreground="#94A3B8" Margin="0,8,0,16"/>
      <ProgressBar Height="6" IsIndeterminate="True" Foreground="#10B981" Background="#1E293B" BorderThickness="0"/>
    </StackPanel>
  </Border>
</Window>
'@
        $window = [Windows.Markup.XamlReader]::Load((New-Object System.Xml.XmlNodeReader ([xml]$xaml)))
        $phase = $window.FindName('PhaseText')
        $timer = New-Object System.Windows.Threading.DispatcherTimer
        $timer.Interval = [TimeSpan]::FromMilliseconds(400)
        $timer.Add_Tick({
            if (Test-Path -LiteralPath $readyFile) {
                $timer.Stop()
                $window.Close()
                return
            }
            try {
                $status = Get-Content -LiteralPath $statusFile -Raw | ConvertFrom-Json
                $label = $null
                foreach ($name in @('mariadb', 'laravel_api', 'python_worker', 'queue_worker', 'scheduler', 'frontend')) {
                    $component = $status.components.$name
                    if ($component -and $component.state -eq 'STARTING') {
                        $label = switch ($name) {
                            'mariadb' { 'Starting database…' }
                            'laravel_api' { 'Starting web server…' }
                            'python_worker' { 'Starting worker…' }
                            'queue_worker' { 'Starting background queue…' }
                            'scheduler' { 'Starting scheduler…' }
                            default { 'Starting…' }
                        }
                        break
                    }
                }
                if (-not $label) {
                    $running = @($status.components.PSObject.Properties | Where-Object { $_.Value.state -eq 'RUNNING' }).Count
                    $label = if ($running -gt 0) { "Starting ApplyMate… ($running services ready)" } else { 'Starting ApplyMate…' }
                }
                $phase.Text = $label
            } catch { }
        })
        $timer.Start()
        $window.ShowDialog() | Out-Null
        $timer.Stop()
    }

    $runspace = [runspacefactory]::CreateRunspace()
    $runspace.ApartmentState = 'STA'
    $runspace.ThreadOptions = 'ReuseThread'
    $runspace.Open()
    $ps = [powershell]::Create()
    $ps.Runspace = $runspace
    $null = $ps.AddScript($splash).AddArgument($ReadyFile).AddArgument($StatusFile)
    return @{ PowerShell = $ps; Handle = $ps.BeginInvoke(); ReadyFile = $ReadyFile }
}

function Stop-StartupSplash($Splash) {
    if ($null -eq $Splash) { return }
    try { Set-Content -LiteralPath $Splash.ReadyFile -Value 'close' -Force } catch { }
    try { $Splash.PowerShell.EndInvoke($Splash.Handle) } catch { }
    try { $Splash.PowerShell.Dispose() } catch { }
    Remove-Item -LiteralPath $Splash.ReadyFile -Force -ErrorAction SilentlyContinue
}

# Process-scoped offline configuration; nothing global is changed.
if (Test-Path -LiteralPath (Join-Path $root 'runtime\webview2') -PathType Container) {
    $env:WEBVIEW2_BROWSER_EXECUTABLE_FOLDER = Join-Path $root 'runtime\webview2'
}
$env:PLAYWRIGHT_BROWSERS_PATH = Join-Path $root 'runtime\chromium'
$env:PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD = '1'
$env:APPLYMATE_USER_DATA_ROOT = $userData
$env:APPLYMATE_STATE_DIR = $state

$orchestratorArgs = @(
    'start',
    '--install-root', $root,
    '--user-data-root', $userData,
    '--state-dir', $state
)
# Test-only override. Production leaves this unset and uses 3313.
if (-not [string]::IsNullOrWhiteSpace($env:APPLYMATE_TEST_MARIADB_PORT)) {
    $orchestratorArgs += @('--mariadb-port', $env:APPLYMATE_TEST_MARIADB_PORT)
}

$splash = $null
if (-not $AcceptanceMode) {
    try {
        $splash = Start-StartupSplash `
            -ReadyFile (Join-Path ([System.IO.Path]::GetTempPath()) ('applymate-splash-' + [guid]::NewGuid().ToString('N'))) `
            -StatusFile (Join-Path $state 'startup-status.json')
    } catch {
        $splash = $null
    }
}

& $python $orchestrator @orchestratorArgs *>> $log
$orchestratorExit = $LASTEXITCODE
Stop-StartupSplash $splash
if ($orchestratorExit -ne 0) {
    if (-not $AcceptanceMode) {
        Add-Type -AssemblyName PresentationFramework
        [System.Windows.MessageBox]::Show(
            "ApplyMate could not start its local services.`nDetails: $state\startup-status.json",
            'ApplyMate startup failed') | Out-Null
    }
    exit 1
}

if ($NoShell) {
    exit 0
}

$shell = Start-Process -FilePath (Join-Path $root 'ApplyMate.exe') -WorkingDirectory $root -PassThru -Wait
& $python $orchestrator stop --install-root $root --user-data-root $userData --state-dir $state *>> $log
