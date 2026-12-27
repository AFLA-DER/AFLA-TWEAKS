<#
.SYNOPSIS
    Smoke test of AFLA TWEAKS: opens every page, Settings tab, panel and
    first-run step of the debug build, one at a time, and checks that none of
    them crashes.

.DESCRIPTION
    Each case starts the debug build with the development variables that open
    one screen (AFLA_DEV_PAGE, AFLA_DEV_PANEL, ...), waits a few seconds, then
    checks that the app is still running and printed no panic. Debug builds
    stop on mistakes that release builds would hide (for example two hover
    listeners on one element), so this finds them before users do.

    The app's data goes to a new temporary folder: the real one
    (%APPDATA%\AFLA TWEAKS) is never touched. Nothing is installed or changed
    in Windows: the cases only open screens.

.PARAMETER Seconds
    How long each screen stays open before it is checked (default 5).

.PARAMETER SkipBuild
    Uses the debug build as it is, without running cargo build first.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\smoke-test.ps1
#>
param(
    [int]$Seconds = 5,
    [switch]$SkipBuild,
    # Several copies can run at the same time, each on its own part of the screens.
    [int]$Part = 1,
    [int]$Parts = 1
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root 'target\debug\afla-tweaks.exe'

if (-not $SkipBuild) {
    Write-Host 'Building the debug version...'
    Push-Location $root
    try {
        cargo build -p afla-app
        if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
    } finally {
        Pop-Location
    }
}
if (-not (Test-Path $exe)) { throw "Debug build not found: $exe" }

# Two data folders: Pro mode (every page shows) and Base mode (the menu with
# "Coming soon"). Both skip the first-run setup and the opening animation.
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("afla-smoke-" + [guid]::NewGuid().ToString('N'))
$utf8 = New-Object System.Text.UTF8Encoding $false
function New-DataFolder([string]$name, [string]$settings) {
    $dir = Join-Path $work $name
    New-Item -ItemType Directory -Force $dir | Out-Null
    [System.IO.File]::WriteAllText((Join-Path $dir 'settings.json'), $settings, $utf8)
    [System.IO.File]::WriteAllText((Join-Path $dir 'welcome.json'), '{"done": true}', $utf8)
    $dir
}
$pro = New-DataFolder 'pro' '{"mode": "pro", "intro": false, "search_bar": "center"}'
$base = New-DataFolder 'base' '{"mode": "base", "intro": false, "menu_position": "left"}'
# New users' layout: the menu at the top, full or icons only.
$baseTop = New-DataFolder 'base-top' '{"mode": "base", "intro": false, "menu_position": "top"}'
$baseRail = New-DataFolder 'base-rail' '{"mode": "base", "intro": false, "menu_position": "top", "sidebar": "compact"}'
# Pro with "Program by program" installs (the order list with its switches),
# and Pro with the biggest text (windows that must stack their parts).
$perProgram = New-DataFolder 'pro-per-program' '{"mode": "pro", "intro": false, "internet": {"programs": "allowed"}, "programs": {"install_mode": "per_program"}}'
$bigText = New-DataFolder 'pro-big-text' '{"mode": "pro", "intro": false, "text_scale": 200}'
# Two services already changed from "Tailored services".
$tailored = New-DataFolder 'pro-tailored' '{"mode": "pro", "intro": false}'
[IO.File]::WriteAllText("$tailored\service-plan.json", '{"set": {"mapsbroker": "disabled", "storsvc": "manual"}}')
# Programs › Installed, with the chosen programs' bar and what opens from it
# (the schedule is off: test runs never start it anyway).
$installed = New-DataFolder 'pro-installed' '{"mode": "pro", "intro": false, "internet": {"programs": "allowed"}, "programs": {"installed_view": true}}'
# Programs › Startup in both modes (PRD 6.4): needs no Internet permission.
$startupPro = New-DataFolder 'pro-startup' '{"mode": "pro", "intro": false, "programs": {"startup_view": true}}'
$startupBase = New-DataFolder 'base-startup' '{"mode": "base", "intro": false, "programs": {"startup_view": true}}'
# The app's own color with compact rows (0.4.0).
$compact = New-DataFolder 'pro-compact' '{"mode": "pro", "intro": false, "accent": "green", "compact_rows": true}'
# The widest font (0.5.0).
$dyslexia = New-DataFolder 'pro-dyslexia' '{"mode": "pro", "intro": false, "font": "open_dyslexic"}'
# Disk space in each style, with the preview.
$disk = @{}
foreach ($style in 'icons', 'large', 'map') {
    $disk[$style] = New-DataFolder "pro-disk-$style" ('{"mode": "pro", "intro": false, "storage": {"style": "' + $style + '", "preview": true, "hide_hidden": true, "hide_extensions": true}}')
}
$fresh = Join-Path $work 'fresh'
New-Item -ItemType Directory -Force $fresh | Out-Null

# Every case: a name, its data folder and the variables that open its screen.
$cases = New-Object System.Collections.Generic.List[object]
function Add-Case([string]$name, [string]$data, [hashtable]$vars) {
    $cases.Add([pscustomobject]@{ Name = $name; Data = $data; Vars = $vars })
}
$pages = 'dashboard', 'monitor', 'processes', 'services', 'tasks', 'cleaner',
    'storage', 'disk-test', 'optimize', 'power', 'personalize', 'network', 'programs', 'linux', 'downloads',
    'diagnostics', 'repairs', 'hardware', 'drivers',
    'keyboard', 'mouse', 'macros', 'usb', 'backup', 'logs', 'roadmap', 'settings'
foreach ($page in $pages) { Add-Case "page $page" $pro @{ AFLA_DEV_PAGE = $page } }
$tabs = 'appearance', 'general', 'account', 'shortcuts', 'notifications', 'permissions',
    'data', 'news', 'about'
foreach ($tab in $tabs) {
    Add-Case "settings $tab" $pro @{ AFLA_DEV_PAGE = 'settings'; AFLA_DEV_SETTINGS_TAB = $tab }
}
foreach ($page in 'dashboard', 'monitor', 'cleaner', 'downloads', 'backup') {
    Add-Case "options of $page" $pro @{ AFLA_DEV_PAGE = $page; AFLA_DEV_OPTIONS = $page }
}
Add-Case 'import, what to take' $pro @{ AFLA_DEV_PAGE = 'settings'; AFLA_DEV_SETTINGS_TAB = 'data'; AFLA_DEV_IMPORT = '1' }
foreach ($panel in 'notifications', 'downloads', 'profile') {
    Add-Case "panel $panel" $pro @{ AFLA_DEV_PAGE = 'optimize'; AFLA_DEV_PANEL = $panel }
}
Add-Case 'downloads examples' $pro @{ AFLA_DEV_PAGE = 'optimize'; AFLA_DEV_PANEL = 'downloads'; AFLA_DEV_DOWNLOADS = '1' }
Add-Case 'search' $pro @{ AFLA_DEV_PAGE = 'settings'; AFLA_DEV_SEARCH = 'tema' }
Add-Case 'profile editor' $pro @{ AFLA_DEV_PAGE = 'settings'; AFLA_DEV_PROFILE_EDITOR = '1' }
Add-Case 'title bar menu' $pro @{ AFLA_DEV_PAGE = 'optimize'; AFLA_DEV_TITLE_MENU = '1' }
Add-Case 'title bar customizer' $pro @{ AFLA_DEV_PAGE = 'optimize'; AFLA_DEV_CUSTOMIZE = '1' }
Add-Case 'whats new' $pro @{ AFLA_DEV_PAGE = 'optimize'; AFLA_DEV_CHANGELOG = '1' }
Add-Case 'whats new, big text' $bigText @{ AFLA_DEV_PAGE = 'optimize'; AFLA_DEV_CHANGELOG = '1' }
Add-Case 'text size sign' $pro @{ AFLA_DEV_PAGE = 'optimize'; AFLA_DEV_ZOOM_TOAST = '1' }
Add-Case 'programs selection' $pro @{ AFLA_DEV_PAGE = 'programs'; AFLA_DEV_PROGRAM_SELECT = 'Mozilla.Firefox,7zip.7zip' }
Add-Case 'programs order, per program' $perProgram @{ AFLA_DEV_PAGE = 'programs'; AFLA_DEV_PROGRAM_SELECT = 'Mozilla.Firefox,7zip.7zip,VideoLAN.VLC'; AFLA_DEV_PROGRAMS_POPUP = 'order' }
Add-Case 'programs later' $perProgram @{ AFLA_DEV_PAGE = 'programs'; AFLA_DEV_PROGRAM_SELECT = 'Mozilla.Firefox,7zip.7zip'; AFLA_DEV_PROGRAMS_POPUP = 'later' }
Add-Case 'programs installed, chosen' $installed @{ AFLA_DEV_PAGE = 'programs'; AFLA_DEV_PROGRAM_SELECT = 'Mozilla.Firefox,7zip.7zip' }
Add-Case 'programs filter list' $installed @{ AFLA_DEV_PAGE = 'programs'; AFLA_DEV_PROGRAMS_POPUP = 'filter' }
Add-Case 'programs uninstall question' $installed @{ AFLA_DEV_PAGE = 'programs'; AFLA_DEV_PROGRAM_SELECT = 'Mozilla.Firefox'; AFLA_DEV_PROGRAMS_POPUP = 'uninstall' }
Add-Case 'programs leftovers' $installed @{ AFLA_DEV_PAGE = 'programs'; AFLA_DEV_PROGRAMS_POPUP = 'leftovers' }
Add-Case 'programs startup, pro' $startupPro @{ AFLA_DEV_PAGE = 'programs'; AFLA_DEV_STARTUP = 'boot' }
Add-Case 'programs startup, base' $startupBase @{ AFLA_DEV_PAGE = 'programs' }
# Cleanup (PRD 6.3) in Base and with big text; Pro is in the page list above.
Add-Case 'cleanup, base' $base @{ AFLA_DEV_PAGE = 'cleaner' }
Add-Case 'cleanup, big text' $bigText @{ AFLA_DEV_PAGE = 'cleaner' }
# The installer and the uninstaller (PRD 6.13): only shown, nothing is clicked.
Add-Case 'installer' $pro @{ AFLA_DEV_INSTALLER = 'install' }
Add-Case 'uninstaller' $pro @{ AFLA_DEV_INSTALLER = 'uninstall' }
foreach ($step in 'docs', 'restore', 'import', 'kit', 'open', 'failed', 'accepted', 'unticked', 'clean', 'leaving', 'gone', 'restore-only', 'restored') {
    Add-Case "installer, $step" $pro @{ AFLA_DEV_INSTALLER = 'install'; AFLA_DEV_INSTALLER_STEP = $step }
}
foreach ($moment in '0.5', '1.2', '2') {
    Add-Case "installer at work, $moment" $pro @{ AFLA_DEV_INSTALLER = 'install'; AFLA_DEV_INSTALLER_STEP = 'work'; AFLA_DEV_INSTALLER_SHOW = $moment }
}
Add-Case 'uninstaller at work' $pro @{ AFLA_DEV_INSTALLER = 'uninstall'; AFLA_DEV_INSTALLER_STEP = 'work'; AFLA_DEV_INSTALLER_SHOW = '0.5' }
Add-Case 'programs leftovers, big text' $bigText @{ AFLA_DEV_PAGE = 'programs'; AFLA_DEV_PROGRAMS_POPUP = 'leftovers' }
Add-Case 'programs later, typed' $perProgram @{ AFLA_DEV_PAGE = 'programs'; AFLA_DEV_PROGRAM_SELECT = 'Mozilla.Firefox,7zip.7zip'; AFLA_DEV_PROGRAMS_POPUP = 'later-custom' }
Add-Case 'programs later, typed, big text' $bigText @{ AFLA_DEV_PAGE = 'programs'; AFLA_DEV_PROGRAM_SELECT = 'Mozilla.Firefox'; AFLA_DEV_PROGRAMS_POPUP = 'later-custom' }
Add-Case 'automatic updates, list open' $installed @{ AFLA_DEV_PAGE = 'programs'; AFLA_DEV_PROGRAMS_POPUP = 'schedule-pick' }
Add-Case 'top menu app, big text' $bigText @{ AFLA_DEV_PAGE = 'backup'; AFLA_DEV_TOP_OPEN = 'app' }
Add-Case 'automatic updates' $installed @{ AFLA_DEV_PAGE = 'programs'; AFLA_DEV_PROGRAMS_POPUP = 'schedule' }
Add-Case 'automatic updates, base' $base @{ AFLA_DEV_PAGE = 'programs'; AFLA_DEV_PROGRAMS_POPUP = 'schedule' }
Add-Case 'base menu' $base @{ AFLA_DEV_PAGE = 'optimize' }
Add-Case 'base home' $base @{ AFLA_DEV_PAGE = 'dashboard' }
Add-Case 'base floating menu' $base @{ AFLA_DEV_PAGE = 'optimize'; AFLA_DEV_MENU_OPEN = '1' }
Add-Case 'base top menu' $baseTop @{ AFLA_DEV_PAGE = 'optimize' }
Add-Case 'base top menu, a section open' $baseTop @{ AFLA_DEV_PAGE = 'optimize'; AFLA_DEV_TOP_OPEN = 'problems' }
Add-Case 'base top icons' $baseRail @{ AFLA_DEV_PAGE = 'optimize' }
# The smallest window, as on a screen turned upright, with the menu at the top
# and at the side, and with the button of a new version in the title bar.
foreach ($page in 'dashboard', 'optimize', 'services', 'tasks', 'hardware', 'settings') {
    Add-Case "slim window, $page" $pro @{ AFLA_DEV_PAGE = $page; AFLA_DEV_WINDOW_SIZE = '720x800' }
    Add-Case "slim window, side menu, $page" $base @{ AFLA_DEV_PAGE = $page; AFLA_DEV_WINDOW_SIZE = '720x800' }
}
Add-Case 'slim window, new version' $bigText @{ AFLA_DEV_PAGE = 'optimize'; AFLA_DEV_WINDOW_SIZE = '720x800'; AFLA_DEV_UPDATE = '0.6.0'; AFLA_DEV_UPDATE_STAGE = 'found' }
# New in 0.4.0: the color and compact rows, the questions of Settings (nothing
# is clicked), the core temperatures (made up) and the legal notice.
foreach ($page in 'dashboard', 'processes', 'services', 'optimize', 'programs', 'backup') {
    Add-Case "compact rows, $page" $compact @{ AFLA_DEV_PAGE = $page }
}
Add-Case 'color picker' $pro @{ AFLA_DEV_PAGE = 'settings'; AFLA_DEV_PICKER = '3366FF' }
Add-Case 'color picker, low contrast' $pro @{ AFLA_DEV_PAGE = 'settings'; AFLA_DEV_PICKER = '101010' }
Add-Case 'close question' $pro @{ AFLA_DEV_PAGE = 'settings'; AFLA_DEV_SETTINGS_TAB = 'general'; AFLA_DEV_SETTINGS_ASK = 'close' }
Add-Case 'restart to update question' $pro @{ AFLA_DEV_PAGE = 'dashboard'; AFLA_DEV_SETTINGS_ASK = 'restart' }
# The app's own update at each point: the button in the title bar and its window.
foreach ($stage in 'found', 'page', '42', 'ready', 'restarting', 'download', 'damaged', 'open', 'back') {
    Add-Case "update, $stage" $pro @{ AFLA_DEV_PAGE = 'optimize'; AFLA_DEV_UPDATE = '0.6.0'; AFLA_DEV_UPDATE_STAGE = $stage; AFLA_DEV_UPDATE_OPEN = '1' }
}
Add-Case 'update in Settings' $pro @{ AFLA_DEV_PAGE = 'settings'; AFLA_DEV_SETTINGS_TAB = 'about'; AFLA_DEV_UPDATE = '0.6.0'; AFLA_DEV_UPDATE_STAGE = 'ready' }
Add-Case 'delete data question' $pro @{ AFLA_DEV_PAGE = 'settings'; AFLA_DEV_SETTINGS_TAB = 'data'; AFLA_DEV_SETTINGS_ASK = 'delete' }
Add-Case 'PawnIO question' $pro @{ AFLA_DEV_PAGE = 'monitor'; AFLA_DEV_OPTIONS = 'monitor'; AFLA_DEV_SETTINGS_ASK = 'pawnio' }
Add-Case 'core temperatures' $pro @{ AFLA_DEV_PAGE = 'monitor'; AFLA_DEV_CORES = '1' }
foreach ($state in 'none', 'off', 'key', 'press', 'soon', 'measuring', 'done', 'taken', 'setup') {
    Add-Case "measure with an app, $state" $pro @{ AFLA_DEV_PAGE = 'monitor'; AFLA_DEV_MEASURE = $state }
}
Add-Case 'measure with an app, big text' $bigText @{ AFLA_DEV_PAGE = 'monitor'; AFLA_DEV_MEASURE = 'setup' }
Add-Case 'settings, big text' $bigText @{ AFLA_DEV_PAGE = 'settings' }
Add-Case 'backup, big text' $bigText @{ AFLA_DEV_PAGE = 'backup' }
foreach ($style in 'icons', 'large', 'map') {
    Add-Case "disk space, $style" $disk[$style] @{ AFLA_DEV_PAGE = 'storage'; AFLA_DEV_STORAGE_VIEW = 'C:\Windows'; AFLA_DEV_STORAGE = 'explorer.exe' }
}
Add-Case 'disk space, what is shown' $pro @{ AFLA_DEV_PAGE = 'storage'; AFLA_DEV_STORAGE_VIEW = 'shown' }
Add-Case 'disk space, full screen' $pro @{ AFLA_DEV_PAGE = 'storage'; AFLA_DEV_STORAGE_VIEW = 'full' }
Add-Case 'selection color picker' $pro @{ AFLA_DEV_PAGE = 'personalize'; AFLA_DEV_LOOK_TAB = '1'; AFLA_DEV_PICKER = '8A2BE2' }
# The pictures of Windows in every tab, with values the PC may not have.
foreach ($tab in 0..5) {
    Add-Case "personalization, dark pictures, tab $tab" $pro @{ AFLA_DEV_PAGE = 'personalize'; AFLA_DEV_LOOK_TAB = "$tab"; AFLA_DEV_LOOK = 'dark_apps=1,dark_windows=1,accent_taskbar=1,accent_titles=1,taskbar_buttons=2,start_layout=2,hidden_files=1,compact=1' }
    Add-Case "personalization, light pictures, tab $tab" $pro @{ AFLA_DEV_PAGE = 'personalize'; AFLA_DEV_LOOK_TAB = "$tab"; AFLA_DEV_LOOK = 'dark_apps=0,dark_windows=0,taskbar_search=0,taskbar_screens=0,start_new_apps=0,start_recent_files=0,thumbnails=0,dragging=0,font_smoothing=0' }
}
Add-Case 'legal notice' $pro @{ AFLA_DEV_PAGE = 'dashboard'; AFLA_DEV_LEGAL = '1' }
Add-Case 'tailored services, questions' $pro @{ AFLA_DEV_PAGE = 'services'; AFLA_DEV_SERVICE_PLAN = 'ask' }
Add-Case 'tailored services, apps' $pro @{ AFLA_DEV_PAGE = 'services'; AFLA_DEV_SERVICE_PLAN = 'apps' }
Add-Case 'tailored services, changes' $tailored @{ AFLA_DEV_PAGE = 'services'; AFLA_DEV_SERVICE_PLAN = 'done' }
Add-Case 'tailored services, big text' $bigText @{ AFLA_DEV_PAGE = 'services'; AFLA_DEV_SERVICE_PLAN = 'ask' }
# Linux (0.5.0) with made-up states: no command runs.
foreach ($state in 'firmware', 'install', 'enabling', 'restart', 'services', 'hypervisor', 'installing', 'ask', 'restart-ask', 'adding', 'opening', 'limits', 'setup', 'close-ask', 'desktop-ask') {
    Add-Case "linux, $state" $pro @{ AFLA_DEV_PAGE = 'linux'; AFLA_DEV_LINUX = $state }
}
Add-Case 'linux, big text' $bigText @{ AFLA_DEV_PAGE = 'linux'; AFLA_DEV_LINUX = 'services' }
Add-Case 'linux, setup, big text' $bigText @{ AFLA_DEV_PAGE = 'linux'; AFLA_DEV_LINUX = 'setup' }
# Disk test (0.5.0) with made-up numbers: nothing is written on the drive.
foreach ($state in 'results', 'compare', 'running', 'running-compare') {
    Add-Case "disk test, $state" $pro @{ AFLA_DEV_PAGE = 'disk-test'; AFLA_DEV_DISK_TEST = $state }
}
Add-Case 'disk test, big text' $bigText @{ AFLA_DEV_PAGE = 'disk-test'; AFLA_DEV_DISK_TEST = 'compare' }
Add-Case 'color blind mode' $pro @{ AFLA_DEV_PAGE = 'hardware'; AFLA_DEV_FILTER = 'on' }
# Keyboard, mouse, macros and USB (0.5.0) with made-up devices: nothing is heard, changed or played.
foreach ($page in 'keyboard', 'mouse', 'macros', 'usb') {
    Add-Case "$page, Base" $base @{ AFLA_DEV_PAGE = $page }
}
foreach ($state in 'macros', 'draft', 'macro-mouse', 'recording', 'trigger', 'delete', 'macro-on') {
    Add-Case "macros, $state" $pro @{ AFLA_DEV_PAGE = 'macros'; AFLA_DEV_INPUT = $state }
}
Add-Case 'macros, many steps chosen' $pro @{ AFLA_DEV_PAGE = 'macros'; AFLA_DEV_INPUT = 'macro-mouse'; AFLA_DEV_MACRO_MANY = '1' }
foreach ($state in 'remap', 'device', 'asleep', 'locked') {
    Add-Case "mouse, $state" $pro @{ AFLA_DEV_PAGE = 'mouse'; AFLA_DEV_INPUT = $state }
}
Add-Case 'keyboard, remap' $pro @{ AFLA_DEV_PAGE = 'keyboard'; AFLA_DEV_INPUT = 'remap' }
Add-Case 'usb, ports' $pro @{ AFLA_DEV_PAGE = 'usb'; AFLA_DEV_INPUT = 'ports' }
# Each state with its page and the view it is in.
foreach ($row in 'lights keyboard lights', 'switches keyboard depth', 'steps keyboard depth', 'pad keyboard depth', 'pair keyboard depth', 'keys keyboard keys', 'mouse mouse settings', 'games mouse games', 'pick mouse games') {
    $state, $page, $view = $row.Split(' ')
    $data = New-DataFolder "pro-$page-$state" "{`"mode`": `"pro`", `"intro`": false, `"${page}_view`": `"$view`"}"
    Add-Case "$page, $state" $data @{ AFLA_DEV_PAGE = $page; AFLA_DEV_INPUT = $state }
}
$inside = New-DataFolder 'pro-keyboard-inside' '{"mode": "pro", "intro": false, "keyboard_view": "keys", "keys_inside": true}'
Add-Case 'keyboard, wired' $inside @{ AFLA_DEV_PAGE = 'keyboard'; AFLA_DEV_INPUT = 'wired' }
Add-Case 'keyboard, options' $pro @{ AFLA_DEV_PAGE = 'keyboard'; AFLA_DEV_OPTIONS = 'keyboard' }
foreach ($page in 'keyboard', 'mouse', 'usb') {
    $state = @{ keyboard = 'remap'; mouse = 'device'; usb = 'ports' }[$page]
    Add-Case "$page, big text" $bigText @{ AFLA_DEV_PAGE = $page; AFLA_DEV_INPUT = $state }
}
# New in 0.5.0: the advice with made-up facts, and the hints beside it.
foreach ($pc in 'many', 'well', 'unread', 'ignored', 'wait', 'asus') {
    Add-Case "advice, $pc" $pro @{ AFLA_DEV_PAGE = 'dashboard'; AFLA_DEV_ADVICE = $pc }
}
Add-Case 'advice, big text' $bigText @{ AFLA_DEV_PAGE = 'dashboard'; AFLA_DEV_ADVICE = 'many'; AFLA_DEV_HOUR = '23' }
Add-Case 'advice, hints open' $pro @{ AFLA_DEV_PAGE = 'dashboard'; AFLA_DEV_ADVICE = 'many'; AFLA_DEV_HELP_HINT = '1'; AFLA_DEV_SUPPORT_HINT = '1' }
foreach ($page in 'dashboard', 'settings', 'monitor') {
    Add-Case "OpenDyslexic, $page" $dyslexia @{ AFLA_DEV_PAGE = $page; AFLA_DEV_ADVICE = 'many' }
}
# The hidden design catalog, in each preview theme and with the biggest text.
foreach ($theme in 'dark', 'oled', 'light') {
    Add-Case "design catalog $theme" $pro @{ AFLA_DEV_PAGE = 'settings'; AFLA_DEV_CATALOG = $theme }
}
Add-Case 'design catalog, big text' $bigText @{ AFLA_DEV_PAGE = 'settings'; AFLA_DEV_CATALOG = 'dark' }
foreach ($step in 'language', 'explain', 'theme', 'menu', 'profile', 'mode', 'updates', 'backup', 'community') {
    Add-Case "first run $step" $fresh @{ AFLA_DEV_WELCOME = $step }
}

if ($Part -lt 1 -or $Part -gt $Parts) { throw "Part must be from 1 to $Parts" }
$total = $cases.Count
$cases = @(for ($i = $Part - 1; $i -lt $total; $i += $Parts) { $cases[$i] })
Write-Host "Part $Part of ${Parts}: $($cases.Count) of $total screens."

$failed = New-Object System.Collections.Generic.List[string]
$index = 0
foreach ($case in $cases) {
    $index++
    # Only this case's variables, on top of a fixed window.
    Get-ChildItem env: | Where-Object Name -like 'AFLA_DEV_*' | ForEach-Object { Remove-Item "env:$($_.Name)" }
    $env:AFLA_DEV_DATA_DIR = $case.Data
    # The second screen: the author works on the first (their request, 1/12/2026).
    $env:AFLA_DEV_DISPLAY = '2'
    # No administrator request and no console over the author's work.
    $env:AFLA_DEV_NO_RESIDENT = '1'
    $env:AFLA_DEV_WINDOW_SIZE = '1280x800'
    foreach ($key in $case.Vars.Keys) { Set-Item -Path "env:$key" -Value $case.Vars[$key] }
    Remove-Item (Join-Path $case.Data 'window.json') -ErrorAction SilentlyContinue

    $errors = Join-Path $work "case-$index.txt"
    # CreateNoWindow: Start-Process would open a console on the first screen for every case.
    $info = New-Object System.Diagnostics.ProcessStartInfo $exe
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardError = $true
    $process = [System.Diagnostics.Process]::Start($info)
    $output = $process.StandardError.ReadToEndAsync()
    Start-Sleep -Seconds $Seconds
    $exited = $process.HasExited
    if (-not $exited) { Stop-Process -Id $process.Id -Force; $process.WaitForExit() }
    [System.IO.File]::WriteAllText($errors, $output.Result, $utf8)
    $panic = Select-String -Path $errors -Pattern 'panicked' -SimpleMatch -Quiet

    if ($exited -or $panic) {
        $line = (Select-String -Path $errors -Pattern 'panicked' -SimpleMatch | Select-Object -First 1)
        $why = if ($line) { $line.Line.Trim() } else { 'the app closed by itself' }
        $failed.Add("$($case.Name): $why")
        Write-Host ("[{0}/{1}] FAIL {2}" -f $index, $cases.Count, $case.Name) -ForegroundColor Red
    } else {
        Write-Host ("[{0}/{1}] ok   {2}" -f $index, $cases.Count, $case.Name)
    }
}
Get-ChildItem env: | Where-Object Name -like 'AFLA_DEV_*' | ForEach-Object { Remove-Item "env:$($_.Name)" }

Write-Host ''
if ($failed.Count -eq 0) {
    Write-Host "All $($cases.Count) screens opened without crashing." -ForegroundColor Green
    Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
    exit 0
}
Write-Host "$($failed.Count) of $($cases.Count) screens crashed:" -ForegroundColor Red
$failed | ForEach-Object { Write-Host "  $_" }
Write-Host "The console output of each case is in $work"
exit 1
