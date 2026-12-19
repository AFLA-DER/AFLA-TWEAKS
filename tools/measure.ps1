# Measures AFLA TWEAKS' weight (RAM, CPU, video memory, redraws) and how long the window takes to show.
# It uses a test copy, never the normal release: the normal release, started from a dev session,
# re-syncs the real scheduled tasks and Run key. The test copy is the release profile with debug
# assertions on, so the AFLA_DEV_* switches work and AFLA_DEV_DATA_DIR keeps Windows untouched.
#
# Build the test copy once (about 6 minutes the first time):
#   $env:CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS = "true"
#   cargo build --release --target-dir target\measure
#
# Examples:
#   .\tools\measure.ps1                      # Home, 60 seconds
#   .\tools\measure.ps1 -Page processes      # Processes page
#   .\tools\measure.ps1 -StartupRuns 5       # only the time to a visible window, 5 runs
#   .\tools\measure.ps1 -MenuSpike -Runs 20  # tray menu spike: time from the click to a visible menu
#   .\tools\measure.ps1 -TrayMenu -Runs 20   # the icon's menu through the resident: cold, shell hop, warm
#   .\tools\measure.ps1 -Resident            # the resident's memory, handles and CPU
#   add -DryRun to -TrayMenu or -Resident to print what would start, and start nothing
param([string]$Page = "", [int]$Seconds = 60, [int]$StartupRuns = 0, [switch]$MenuSpike, [int]$Runs = 10,
    [switch]$TrayMenu, [switch]$Resident, [switch]$DryRun)

$root = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $root "target\measure\release\afla-tweaks.exe"
if (-not (Test-Path $exe)) { throw "Test copy not found: build it first (see the top of this script)." }
$data = Join-Path $env:TEMP "afla-measure-data"
New-Item -ItemType Directory -Force $data | Out-Null
Set-Content -Path (Join-Path $data "welcome.json") -Value '{"done": true}' -Encoding ascii
$env:AFLA_DEV_DATA_DIR = $data
# Measurements run on the second screen, in the same place every time, so runs can be compared.
if (-not $env:AFLA_DEV_DISPLAY) { $env:AFLA_DEV_DISPLAY = "2" }

# The app's lines: "tray-menu phase <name> <ms> ms" and "tray-menu visible <ms> ms <cold|warm>".
function Add-MenuTimes([string]$file, [hashtable]$into) {
    if (-not (Test-Path $file)) { return }
    foreach ($line in Get-Content $file) {
        if ($line -match '^tray-menu phase (\S+) (-?[0-9.]+) ms') { $name = $Matches[1]; $ms = $Matches[2] }
        elseif ($line -match '^tray-menu visible (-?[0-9.]+) ms') { $name = "visible"; $ms = $Matches[1] }
        else { continue }
        if (-not $into.ContainsKey($name)) { $into[$name] = New-Object System.Collections.Generic.List[double] }
        $into[$name].Add([double]::Parse($ms, [Globalization.CultureInfo]::InvariantCulture))
    }
}

# Median and p90 (nearest rank) of each phase, in the order they happen.
function Format-MenuTimes([string]$title, [hashtable]$times) {
    $rows = foreach ($name in @("main", "platform", "first-render", "opened", "visible")) {
        if (-not $times.ContainsKey($name)) { continue }
        $sorted = @($times[$name] | Sort-Object)
        $n = $sorted.Count
        if ($n % 2) { $median = $sorted[($n - 1) / 2] } else { $median = ($sorted[$n / 2 - 1] + $sorted[$n / 2]) / 2 }
        $p90 = $sorted[[int][math]::Ceiling(0.9 * $n) - 1]
        [pscustomobject]@{
            Phase = $name
            Runs = $n
            Median_ms = [math]::Round($median, 1)
            P90_ms = [math]::Round($p90, 1)
        }
    }
    "--- $title (ms from the click) ---"
    $rows | Format-Table -AutoSize | Out-String -Width 200
}

# Tray plan S0: the menu of the icon by the clock, before the tray exists. Cold: a process started
# with --menu, timed from just before Start-Process. Warm: a running window opens the menu itself
# 10 times, 2 s apart. The menu opens in the bottom-right corner of the second screen and closes by
# itself after 500 ms, so each run starts clean. No resident is involved, so the Explorer hop of an
# elevated resident is not in these numbers.
if ($MenuSpike) {
    $logs = Join-Path $env:TEMP "afla-measure-menu"
    New-Item -ItemType Directory -Force $logs | Out-Null
    $env:AFLA_DEV_MENU_AUTOCLOSE_MS = "500"

    # The click's time, in microseconds since 1970. Not [DateTimeOffset]::UtcNow: in Windows
    # PowerShell it moves only at the system tick (up to 15.6 ms), while the app's clock is precise.
    Add-Type -Namespace M -Name Clock -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("kernel32.dll")] public static extern void GetSystemTimePreciseAsFileTime(out long time);
'@ -ErrorAction SilentlyContinue
    function Get-NowUs {
        [long]$fileTime = 0
        [M.Clock]::GetSystemTimePreciseAsFileTime([ref]$fileTime)
        [long][math]::Floor(($fileTime - 116444736000000000) / 10)
    }

    # Cold: one process per run, its standard error kept in a file of its own.
    $cold = @{}
    for ($i = 0; $i -lt $Runs; $i++) {
        $file = Join-Path $logs "cold-$i.txt"
        $atUs = Get-NowUs
        $p = Start-Process -FilePath $exe -ArgumentList "--menu", "0", "0", "$atUs" -NoNewWindow -PassThru -RedirectStandardError $file
        if (-not $p.WaitForExit(15000)) { Stop-Process -Id $p.Id -Force }
        Add-MenuTimes $file $cold
        Start-Sleep -Milliseconds 700
    }

    # Warm: a window on the Dashboard (a dev start page: no resident, no notice to accept, no focus
    # taken), which opens and closes the menu 10 times.
    $file = Join-Path $logs "warm.txt"
    $env:AFLA_DEV_PAGE = "dashboard"
    $env:AFLA_DEV_MENU_WARM = "1"
    $p = Start-Process -FilePath $exe -NoNewWindow -PassThru -RedirectStandardError $file
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while (-not $p.HasExited -and $sw.ElapsedMilliseconds -lt 60000) {
        Start-Sleep -Milliseconds 500
        $seen = @(Get-Content $file -ErrorAction SilentlyContinue | Where-Object { $_ -match '^tray-menu visible' }).Count
        if ($seen -ge 10) { break }
    }
    Start-Sleep -Milliseconds 1000
    $null = $p.CloseMainWindow()
    if (-not $p.WaitForExit(3000)) { Stop-Process -Id $p.Id -Force }
    Remove-Item Env:AFLA_DEV_MENU_WARM, Env:AFLA_DEV_PAGE, Env:AFLA_DEV_MENU_AUTOCLOSE_MS -ErrorAction SilentlyContinue
    $warm = @{}
    Add-MenuTimes $file $warm

    Format-MenuTimes "cold, $Runs runs" $cold
    Format-MenuTimes "warm" $warm
    "Logs: $logs"
    return
}

# Tray plan S16: the icon's resident on the test copy. It starts outside this shell's app package,
# through Win32_Process.Create, which does not pass on this shell's $env: values: they go in the
# command line. The menus and windows it starts get them through --dev-env, and write their timing
# lines to AFLA_DEV_MENU_LOG. Both modes end only what they started, with the test copy's own
# --resident-exit, and never Stop-Process a program they did not start.
if ($TrayMenu -or $Resident) {
    $logs = Join-Path $env:TEMP "afla-measure-tray"
    New-Item -ItemType Directory -Force $logs | Out-Null
    # The launcher at sign-in opens no window: the runs open it when they need it.
    Set-Content -Path (Join-Path $data "settings.json") -Value '{"start_in_background": true}' -Encoding ascii

    # A development resident of another build would answer instead of the test copy's.
    $sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    $session = (Get-Process -Id $PID).SessionId
    $pipe = "AFLA-TWEAKS-$sid-$session-dev"
    if (@(Get-ChildItem -Path '\\.\pipe\' -ErrorAction SilentlyContinue | Where-Object Name -eq $pipe).Count -gt 0) {
        throw "A development resident is already running. End it with its own program: <its exe> --resident-exit"
    }

    # Bottom-right corner of the work area of the second screen (the first if there is one only).
    # Windows PowerShell is not aware of the screen scale: on a scaled screen these are logical pixels.
    Add-Type -AssemblyName System.Windows.Forms
    $screens = @([Windows.Forms.Screen]::AllScreens)
    $screen = @($screens | Where-Object { -not $_.Primary })[0]
    if (-not $screen) { $screen = $screens[0] }
    $x = $screen.WorkingArea.Right - 1
    $y = $screen.WorkingArea.Bottom - 1

    function Invoke-TestCopy([string[]]$arguments) {
        $out = Join-Path $logs "out.txt"
        if ($DryRun) { Write-Host "would run: `"$exe`" $($arguments -join ' ')"; return @() }
        $p = Start-Process -FilePath $exe -ArgumentList $arguments -NoNewWindow -PassThru -RedirectStandardOutput $out
        if (-not $p.WaitForExit(15000)) { Write-Warning "$($arguments[0]) did not end in 15 s" }
        @(Get-Content $out -ErrorAction SilentlyContinue)
    }

    # The resident's hello and stats, or $null when none answers.
    function Get-ResidentStats {
        $lines = Invoke-TestCopy @("--dev-resident-stats")
        $hello = $lines | Where-Object { $_ -match '^hello pid (\d+) admin (\S+) window_pid (\d+)' } | Select-Object -First 1
        if (-not $hello) { return $null }
        $null = $hello -match '^hello pid (\d+) admin (\S+) window_pid (\d+)'
        $found = [pscustomobject]@{ Pid = [int]$Matches[1]; Admin = $Matches[2]; WindowPid = [int]$Matches[3] }
        $line = $lines | Where-Object { $_ -like 'stats {*' } | Select-Object -First 1
        if ($line) {
            $stats = $line.Substring(6) | ConvertFrom-Json
            $found | Add-Member PrivateMB ([math]::Round($stats.private_bytes / 1MB, 1))
            $found | Add-Member WorkingSetMB ([math]::Round($stats.working_set_bytes / 1MB, 1))
            $found | Add-Member Handles $stats.handles
            $found | Add-Member CpuMs $stats.cpu_ms
        }
        $found
    }

    function Start-TestResident([string]$log, [hashtable]$extra = @{}) {
        $vars = @{
            AFLA_DEV_DATA_DIR = $data
            AFLA_DEV_DISPLAY = $env:AFLA_DEV_DISPLAY
            AFLA_DEV_MENU_AUTOCLOSE_MS = "500"
            AFLA_DEV_MENU_LOG = $log
        }
        foreach ($name in $extra.Keys) { $vars[$name] = $extra[$name] }
        $sets = ($vars.GetEnumerator() | ForEach-Object { "set `"$($_.Key)=$($_.Value)`"&& " }) -join ""
        $line = "cmd /c $sets`"$exe`" --resident"
        if ($DryRun) { Write-Host "would start: $line"; return }
        Remove-Item $log -ErrorAction SilentlyContinue
        $startup = New-CimInstance -ClassName Win32_ProcessStartup -ClientOnly -Property @{ ShowWindow = [uint16]0 }
        $started = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{
            CommandLine = $line
            ProcessStartupInformation = $startup
        }
        if ($started.ReturnValue -ne 0) { throw "Win32_Process.Create failed: $($started.ReturnValue)" }
        $sw = [Diagnostics.Stopwatch]::StartNew()
        while ($sw.ElapsedMilliseconds -lt 15000) {
            $found = Get-ResidentStats
            if ($found) { return $found }
            Start-Sleep -Milliseconds 300
        }
        throw "The test copy's resident did not answer in 15 s."
    }

    function Stop-TestResident {
        $before = Get-ResidentStats
        $null = Invoke-TestCopy @("--resident-exit")
        if ($DryRun) { return }
        if ($before -and (Get-Process -Id $before.Pid -ErrorAction SilentlyContinue)) {
            Write-Warning "The resident (pid $($before.Pid)) is still running."
        }
    }

    # Clicks on the icon, sent by the test copy (`--dev-tray-click`): the resident handles them as
    # the shell's own.
    function Send-Click([string]$kind) {
        $null = Invoke-TestCopy @("--dev-tray-click", $kind, "$x", "$y")
    }

    function Measure-Menus([string]$log) {
        for ($i = 0; $i -lt $Runs; $i++) {
            Send-Click "menu"
            # The menu closes by itself after 500 ms; its process goes with it.
            if (-not $DryRun) { Start-Sleep -Milliseconds 1500 }
        }
        $times = @{}
        Add-MenuTimes $log $times
        $times
    }

    if ($TrayMenu) {
        # Cold, direct: the resident starts each menu's process itself.
        $log = Join-Path $logs "direct.txt"
        $null = Start-TestResident $log
        $direct = Measure-Menus $log
        Stop-TestResident

        # Cold, shell hop: through Explorer, as an elevated resident does, without asking Windows.
        $log = Join-Path $logs "shell.txt"
        $null = Start-TestResident $log @{ AFLA_DEV_FORCE_SHELL_LAUNCH = "1" }
        $shell = Measure-Menus $log
        Stop-TestResident

        # Warm: the window is open, and opens the menu in its own process.
        $log = Join-Path $logs "warm.txt"
        $null = Start-TestResident $log
        Send-Click "open"
        if (-not $DryRun) {
            $sw = [Diagnostics.Stopwatch]::StartNew()
            while ($sw.ElapsedMilliseconds -lt 20000) {
                $found = Get-ResidentStats
                if ($found -and $found.WindowPid -ne 0) { break }
                Start-Sleep -Milliseconds 500
            }
            # The window settles before the first menu.
            Start-Sleep -Seconds 3
        }
        $warm = Measure-Menus $log
        Stop-TestResident

        if ($DryRun) { return }
        Format-MenuTimes "cold, direct, $Runs runs" $direct
        Format-MenuTimes "cold, shell hop, $Runs runs" $shell
        Format-MenuTimes "warm, $Runs runs" $warm
        "Logs: $logs"
        return
    }

    # -Resident: the resident's weight at each stage, as it reports it (Get-Process can't read an
    # elevated resident's memory from here).
    $rows = New-Object System.Collections.Generic.List[object]
    function Add-Stage([string]$stage) {
        $found = Get-ResidentStats
        if ($found) { $found | Add-Member Stage $stage; $rows.Add($found) }
    }
    $log = Join-Path $logs "resident.txt"
    $null = Start-TestResident $log
    if (-not $DryRun) { Start-Sleep -Seconds 10 }
    Add-Stage "10 s after start"
    Send-Click "open"
    if (-not $DryRun) { Start-Sleep -Seconds 8 }
    Add-Stage "window open"
    # Three more connections held open: each is a stats request that stays a moment.
    $extra = @()
    if (-not $DryRun) {
        for ($i = 0; $i -lt 3; $i++) {
            $extra += Start-Process -FilePath $exe -ArgumentList "--dev-resident-stats" -NoNewWindow -PassThru `
                -RedirectStandardOutput (Join-Path $logs "extra-$i.txt")
        }
    }
    Add-Stage "3 more connections"
    foreach ($p in $extra) { $null = $p.WaitForExit(15000) }
    for ($i = 0; $i -lt 50; $i++) { $null = Invoke-TestCopy @("--dev-resident-stats") }
    Add-Stage "after 50 connections"
    $idleFrom = Get-ResidentStats
    if (-not $DryRun) { Start-Sleep -Seconds 60 }
    Add-Stage "after 60 s idle"
    Stop-TestResident
    if ($DryRun) { return }
    $rows | Format-Table Stage, Pid, Admin, WindowPid, PrivateMB, WorkingSetMB, Handles, CpuMs -AutoSize | Out-String -Width 200
    if ($idleFrom -and $rows.Count -gt 0) {
        "CPU over 60 s idle: $($rows[$rows.Count - 1].CpuMs - $idleFrom.CpuMs) ms"
    }
    return
}

if ($StartupRuns -gt 0) {
    $times = @()
    for ($i = 0; $i -lt $StartupRuns; $i++) {
        $sw = [Diagnostics.Stopwatch]::StartNew()
        $p = Start-Process -FilePath $exe -PassThru
        while ($p.MainWindowHandle -eq 0 -and $sw.ElapsedMilliseconds -lt 15000) { Start-Sleep -Milliseconds 5; $p.Refresh() }
        $times += $sw.ElapsedMilliseconds
        Start-Sleep -Milliseconds 1500
        $null = $p.CloseMainWindow(); Start-Sleep -Milliseconds 800
        if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
        Start-Sleep -Milliseconds 700
    }
    "ms to a visible window: " + ($times -join ", ")
    return
}

Add-Type -Namespace M -Name U -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow();
'@ -ErrorAction SilentlyContinue

$env:AFLA_DEV_FPS = "1"
if ($Page) { $env:AFLA_DEV_PAGE = $Page } else { Remove-Item Env:AFLA_DEV_PAGE -ErrorAction SilentlyContinue }
$out = Join-Path $env:TEMP "afla-measure-fps.txt"
$err = Join-Path $env:TEMP "afla-measure-fps-err.txt"
$p = Start-Process -FilePath $exe -PassThru -RedirectStandardOutput $out -RedirectStandardError $err
Start-Sleep -Seconds 15
$cores = [Environment]::ProcessorCount
$rows = @()
$p.Refresh(); $prevCpu = $p.TotalProcessorTime; $prevT = Get-Date
for ($i = 0; $i -lt [int]($Seconds / 5); $i++) {
    Start-Sleep -Seconds 5
    $p.Refresh(); $now = Get-Date; $cpu = $p.TotalProcessorTime
    $pct = ($cpu - $prevCpu).TotalMilliseconds / (($now - $prevT).TotalMilliseconds * $cores) * 100
    $prevCpu = $cpu; $prevT = $now
    $gmem = Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory -ErrorAction SilentlyContinue |
            Where-Object { $_.Name -like "pid_$($p.Id)_*" }
    $rows += [pscustomobject]@{
        t = ($i + 1) * 5
        WS_MB = [math]::Round($p.WorkingSet64 / 1MB, 1)
        Private_MB = [math]::Round($p.PrivateMemorySize64 / 1MB, 1)
        CPU_pct_of_PC = [math]::Round($pct, 2)
        Video_MB = [math]::Round((($gmem | Measure-Object DedicatedUsage -Sum).Sum) / 1MB, 1)
        Threads = $p.Threads.Count
        Foreground = ([M.U]::GetForegroundWindow() -eq $p.MainWindowHandle)
    }
}
$rows | Format-Table -AutoSize | Out-String -Width 200
$null = $p.CloseMainWindow(); Start-Sleep -Seconds 3
if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
"--- redraws per second (last lines) ---"
Get-Content $out -Tail 5 -ErrorAction SilentlyContinue
Get-Content $err -Tail 5 -ErrorAction SilentlyContinue
