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
param([string]$Page = "", [int]$Seconds = 60, [int]$StartupRuns = 0)

$root = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $root "target\measure\release\afla-tweaks.exe"
if (-not (Test-Path $exe)) { throw "Test copy not found: build it first (see the top of this script)." }
$data = Join-Path $env:TEMP "afla-measure-data"
New-Item -ItemType Directory -Force $data | Out-Null
Set-Content -Path (Join-Path $data "welcome.json") -Value '{"done": true}' -Encoding ascii
$env:AFLA_DEV_DATA_DIR = $data
# Measurements run on the second screen, in the same place every time, so runs can be compared.
if (-not $env:AFLA_DEV_DISPLAY) { $env:AFLA_DEV_DISPLAY = "2" }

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
