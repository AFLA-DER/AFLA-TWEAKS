# Renders assets/brand/banner.xaml to assets/banner.png at 2x (2560x1280) using WPF, built into Windows.
# Numbers and chart come from assets/brand/stats.json (see update-stats.ps1).
# Fonts (SIL Open Font License) are downloaded once from Google Fonts into -Fonts if missing.
# Usage: powershell -STA -File assets\brand\render-banner.ps1

param(
    [string]$Fonts = (Join-Path $env:TEMP "afla-brand-fonts"),
    [string]$StatsFile = "",  # default: assets/brand/stats.json
    [string]$OutFile = ""    # default: assets/banner.png
)

$ErrorActionPreference = "Stop"

$brandDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$assetsDir = Split-Path -Parent $brandDir
if (-not $StatsFile) { $StatsFile = Join-Path $brandDir "stats.json" }
if (-not $OutFile) { $OutFile = Join-Path $assetsDir "banner.png" }

if ([Threading.Thread]::CurrentThread.ApartmentState -ne "STA") {
    powershell -NoProfile -STA -File $MyInvocation.MyCommand.Path -Fonts $Fonts -StatsFile $StatsFile -OutFile $OutFile
    exit $LASTEXITCODE
}

Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase
$inv = [Globalization.CultureInfo]::InvariantCulture
$en = [Globalization.CultureInfo]::GetCultureInfo("en-US")

# --- Fonts: static instances, file name -> Google Fonts css2 family spec ---
$fontSpecs = [ordered]@{
    "Archivo-125-900"  = "Archivo:wdth,wght@125,900"
    "Archivo-1125-700" = "Archivo:wdth,wght@112.5,700"
    "Archivo-1125-800" = "Archivo:wdth,wght@112.5,800"
    "Archivo-100-400"  = "Archivo:wdth,wght@100,400"
    "Archivo-100-500"  = "Archivo:wdth,wght@100,500"
    "Archivo-100-600"  = "Archivo:wdth,wght@100,600"
    "JBMono-500"       = "JetBrains+Mono:wght@500"
    "JBMono-700"       = "JetBrains+Mono:wght@700"
}
New-Item -ItemType Directory -Force $Fonts | Out-Null
foreach ($name in $fontSpecs.Keys) {
    $file = Join-Path $Fonts "$name.ttf"
    if (Test-Path $file) { continue }
    $css = curl.exe -fsSL "https://fonts.googleapis.com/css2?family=$($fontSpecs[$name])"
    $match = [regex]::Match(($css -join "`n"), "url\((https://[^)]+\.ttf)\)")
    if (-not $match.Success) { throw "No TTF found for $name" }
    curl.exe -fsSL $match.Groups[1].Value -o $file
}

# --- Stats ---
$stats = Get-Content -Raw $StatsFile | ConvertFrom-Json
$series = @($stats.downloads | Where-Object { $_ } | Select-Object -Last 12)
$stars = [int]$stats.stars
$total = if ($series.Count) { [int]$series[-1].total } else { 0 }

function Format-Date([string]$iso) {
    [datetime]::ParseExact($iso, "yyyy-MM-dd", $inv).ToString("MMM d", $en).ToUpper()
}

function Get-NiceMax([double]$max) {
    if ($max -le 0) { return 2 }
    $base = [math]::Pow(10, [math]::Floor([math]::Log10($max)))
    foreach ($m in 1, 2, 4, 10) {
        $v = $m * $base
        if ($v -ge $max -and ($v % 2) -eq 0) { return $v }
    }
    return 10 * $base
}

$w = 354; $h = 110
$lineBrush = "#262628"
$sb = New-Object Text.StringBuilder
$monoAttrs = 'FontFamily="{StaticResource Mono}" FontWeight="Medium" FontSize="16" Foreground="{StaticResource Dim}"'

if ($series.Count -ge 2) {
    $nice = Get-NiceMax ([double]($series | Measure-Object -Property total -Maximum).Maximum)
    foreach ($y in 0, ($h / 2), $h) {
        [void]$sb.Append("<Line X1=`"0`" Y1=`"$y`" X2=`"$w`" Y2=`"$y`" Stroke=`"$lineBrush`" StrokeThickness=`"1`"/>")
    }
    [void]$sb.Append("<TextBlock Canvas.Left=`"2`" Canvas.Top=`"3`" Text=`"$(([double]$nice).ToString('N0', $en))`" $monoAttrs/>")
    [void]$sb.Append("<TextBlock Canvas.Left=`"2`" Canvas.Top=`"$($h / 2 - 22)`" Text=`"$(([double]($nice / 2)).ToString('N0', $en))`" $monoAttrs/>")

    $pts = for ($i = 0; $i -lt $series.Count; $i++) {
        $x = $i * $w / ($series.Count - 1)
        $y = $h - ([double]$series[$i].total / $nice * $h)
        "{0},{1}" -f $x.ToString("F2", $inv), $y.ToString("F2", $inv)
    }
    $line = $pts -join " "
    $area = "M" + ($pts -join " L") + " L$w,$h L0,$h Z"
    [void]$sb.Append("<Path Data=`"$area`"><Path.Fill><LinearGradientBrush StartPoint=`"0,0`" EndPoint=`"0,1`"><GradientStop Color=`"#5200E070`" Offset=`"0`"/><GradientStop Color=`"#0000E070`" Offset=`"1`"/></LinearGradientBrush></Path.Fill></Path>")
    [void]$sb.Append("<Polyline Points=`"$line`" Stroke=`"{StaticResource Green}`" StrokeThickness=`"3`" StrokeLineJoin=`"Round`" StrokeStartLineCap=`"Round`" StrokeEndLineCap=`"Round`"/>")
    $last = $pts[-1].Split(",")
    $cx = [double]::Parse($last[0], $inv) - 5; $cy = [double]::Parse($last[1], $inv) - 5
    [void]$sb.Append("<Ellipse Canvas.Left=`"$($cx.ToString('F2', $inv))`" Canvas.Top=`"$($cy.ToString('F2', $inv))`" Width=`"10`" Height=`"10`" Fill=`"{StaticResource Green}`"/>")

    $xStart = Format-Date $series[0].date
    $xEnd = Format-Date $series[-1].date
    $status = "AS OF $xEnd"
} else {
    # Empty state before the first release
    [void]$sb.Append("<Line X1=`"0`" Y1=`"$h`" X2=`"$w`" Y2=`"$h`" Stroke=`"$lineBrush`" StrokeThickness=`"1`"/>")
    [void]$sb.Append("<Line X1=`"0`" Y1=`"$($h / 2)`" X2=`"$w`" Y2=`"$($h / 2)`" Stroke=`"$lineBrush`" StrokeThickness=`"1`" StrokeDashArray=`"2 4`"/>")
    [void]$sb.Append("<TextBlock Canvas.Left=`"0`" Canvas.Top=`"$($h / 2 - 34)`" Width=`"$w`" TextAlignment=`"Center`" Text=`"Chart starts with the first release`" FontFamily=`"{StaticResource Text}`" FontWeight=`"Medium`" FontSize=`"17`" Foreground=`"{StaticResource Muted}`"/>")
    $xStart = ""
    $xEnd = ""
    $status = "NO RELEASE YET"
}

# --- Build and render ---
$fontsUri = ([Uri]((Resolve-Path $Fonts).Path + "\")).AbsoluteUri
$xaml = [IO.File]::ReadAllText((Join-Path $brandDir "banner.xaml"), [Text.Encoding]::UTF8)
$values = [ordered]@{
    "@FONTS@"     = $fontsUri
    "@DOWNLOADS@" = ([double]$total).ToString("N0", $en)
    "@STARS@"     = ([double]$stars).ToString("N0", $en)
    "@STATUS@"    = $status
    "@XSTART@"    = $xStart
    "@XEND@"      = $xEnd
    "@CHART@"     = $sb.ToString()
}
foreach ($key in $values.Keys) { $xaml = $xaml.Replace($key, $values[$key]) }

$root = [Windows.Markup.XamlReader]::Parse($xaml)

$logo = New-Object Windows.Media.Imaging.BitmapImage
$logo.BeginInit()
$logo.CacheOption = [Windows.Media.Imaging.BitmapCacheOption]::OnLoad
$logo.UriSource = [Uri](Join-Path $assetsDir "icon-256.png")
$logo.EndInit()
$root.FindName("Logo").Source = $logo

$root.Measure((New-Object Windows.Size 1280, 640))
$root.Arrange((New-Object Windows.Rect 0, 0, 1280, 640))
$root.UpdateLayout()

$bitmap = New-Object Windows.Media.Imaging.RenderTargetBitmap 2560, 1280, 192, 192, ([Windows.Media.PixelFormats]::Pbgra32)
$bitmap.Render($root)

$encoder = New-Object Windows.Media.Imaging.PngBitmapEncoder
$encoder.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bitmap))
$stream = [IO.File]::Create($OutFile)
try { $encoder.Save($stream) } finally { $stream.Close() }

Write-Output "Saved $OutFile (downloads: $total, stars: $stars)"
