# Renders assets/brand/banner.xaml to assets/banner.png, and in Italian to assets/banner-it.png, at 2x (2560x1280)
# using WPF, built into Windows. With -Language only that one, in -OutFile.
# Numbers and lines come from assets/brand/stats.json (see update-stats.ps1).
# The chart has two lines, downloads in red and stars in yellow, with one point per day: the totals, so that they
# grow day by day. Each line has its own scale, because the downloads are many more than the stars.
# Fonts (SIL Open Font License) are downloaded once from Google Fonts into -Fonts if missing.
# Usage: powershell -STA -File assets\brand\render-banner.ps1

param(
    [string]$Fonts = (Join-Path $env:TEMP "afla-brand-fonts"),
    [string]$StatsFile = "",  # default: assets/brand/stats.json
    [string]$OutFile = "",   # default: assets/banner.png; the Italian one stands beside it, as banner-it.png
    [string]$Language = ""   # en or it; default: both
)

$ErrorActionPreference = "Stop"

$brandDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$assetsDir = Split-Path -Parent $brandDir
if (-not $StatsFile) { $StatsFile = Join-Path $brandDir "stats.json" }
if (-not $OutFile) { $OutFile = Join-Path $assetsDir "banner.png" }

if (-not $Language) {
    & $PSCommandPath -Language en -Fonts $Fonts -StatsFile $StatsFile -OutFile $OutFile
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    & $PSCommandPath -Language it -Fonts $Fonts -StatsFile $StatsFile -OutFile ($OutFile -replace "\.png$", "-it.png")
    exit $LASTEXITCODE
}

if ([Threading.Thread]::CurrentThread.ApartmentState -ne "STA") {
    powershell -NoProfile -STA -File $PSCommandPath -Language $Language -Fonts $Fonts -StatsFile $StatsFile -OutFile $OutFile
    exit $LASTEXITCODE
}

Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase
$inv = [Globalization.CultureInfo]::InvariantCulture

# --- Words, and how each language writes numbers and days ---
$words = @{
    en = @{
        Culture = "en-US"; Day = "MMM d"
        Tagline = "Monitor, clean and optimize Windows&#160;11."
        Free = "Free"; Open = "Open source"; Account = "No account"
        Downloads = "DOWNLOADS"; Stars = "STARS"
    }
    it = @{
        Culture = "it-IT"; Day = "d MMM"
        Tagline = "Monitora, pulisci e ottimizza Windows&#160;11."
        Free = "Gratuito"; Open = "Open source"; Account = "Senza account"
        Downloads = "DOWNLOAD"; Stars = "STELLE"
    }
}[$Language]
if (-not $words) { throw "No words for the language $Language" }
$culture = [Globalization.CultureInfo]::GetCultureInfo($words.Culture)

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
$days = @{}
foreach ($entry in $stats.days) { $days[$entry.date] = $entry }
if (-not $days.Count) { throw "No days in $StatsFile" }
$last = [datetime]::ParseExact(($days.Keys | Sort-Object | Select-Object -Last 1), "yyyy-MM-dd", $inv)
$total = $days[$last.ToString("yyyy-MM-dd")].downloads
$stars = $days[$last.ToString("yyyy-MM-dd")].stars

# The totals: 9,999 stays whole, above it 12.3K, 456K, 7.8M. On the scales, where there is less room: 999, 1.2K, 12K.
# Always cut, never rounded up.
function Format-Count($number, [double]$whole = 10000, [double]$decimal = 100) {
    $size = [double]$number
    if ($size -lt $whole) { return $size.ToString("N0", $culture) }
    $unit = 0
    while ($size -ge 1000) { $size /= 1000; $unit++ }
    $digits = if ($size -lt $decimal) { [math]::Floor($size * 10) / 10 } else { [math]::Floor($size) }
    $digits.ToString("0.#", $culture) + @("", "K", "M", "B")[$unit]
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

# --- Chart: the last 30 days; a line goes straight over the days nobody read, no point is made up for them ---
$w = 540; $h = 210
$dates = @($days.Keys | Sort-Object | Where-Object { [datetime]$_ -gt $last.AddDays(-30) })
$first = [datetime]$dates[0]
$span = [math]::Max(1, ($last - $first).Days)
$side = 56; $plotWidth = $w - 2 * $side  # the downloads' scale stands on the left of the lines, the stars' on the right
$sb = New-Object Text.StringBuilder
foreach ($y in 0, ($h / 2), $h) {
    [void]$sb.Append("<Line X1=`"$side`" Y1=`"$y`" X2=`"$($w - $side)`" Y2=`"$y`" Stroke=`"#24FFFFFF`" StrokeThickness=`"1`" StrokeDashArray=`"2 5`"/>")
}

$lines = @(
    @{ Name = "stars"; Color = "E3B341"; Label = "Canvas.Left=`"$($w - $side + 20)`"" }
    @{ Name = "downloads"; Color = "FF0033"; Label = "Canvas.Right=`"$($w - $side + 14)`"" }
)
foreach ($line in $lines) {
    $known = @($dates | Where-Object { $null -ne $days[$_].($line.Name) })
    if (-not $known.Count) { continue }
    $nice = Get-NiceMax ($known | ForEach-Object { $days[$_].($line.Name) } | Measure-Object -Maximum).Maximum
    $points = @($known | ForEach-Object {
        $x = $side + ([datetime]$_ - $first).Days * $plotWidth / $span
        $y = $h - $days[$_].($line.Name) / $nice * $h
        [string]::Format($inv, "{0:F2},{1:F2}", $x, $y)
    })
    $from = $points[0].Split(",")[0]
    $to, $end = $points[-1].Split(",")
    $color = $line.Color
    [void]$sb.Append("<Path Data=`"M$($points -join ' L') L$to,$h L$from,$h Z`"><Path.Fill><LinearGradientBrush StartPoint=`"0,0`" EndPoint=`"0,1`"><GradientStop Color=`"#59$color`" Offset=`"0`"/><GradientStop Color=`"#00$color`" Offset=`"1`"/></LinearGradientBrush></Path.Fill></Path>")
    # The line twice: blurred, for its light, then sharp
    $stroke = "Stroke=`"#$color`" StrokeLineJoin=`"Round`" StrokeStartLineCap=`"Round`" StrokeEndLineCap=`"Round`""
    [void]$sb.Append("<Polyline Points=`"$($points -join ' ')`" $stroke StrokeThickness=`"8`" Opacity=`"0.55`"><Polyline.Effect><BlurEffect Radius=`"22`"/></Polyline.Effect></Polyline>")
    [void]$sb.Append("<Polyline Points=`"$($points -join ' ')`" $stroke StrokeThickness=`"4.5`"/>")
    foreach ($dot in @{ Size = 26; Alpha = "3D" }, @{ Size = 14; Alpha = "FF" }) {
        [void]$sb.Append([string]::Format($inv, '<Ellipse Canvas.Left="{0:F2}" Canvas.Top="{1:F2}" Width="{2}" Height="{2}" Fill="#{3}{4}"/>',
            ([double]::Parse($to, $inv) - $dot.Size / 2), ([double]::Parse($end, $inv) - $dot.Size / 2), $dot.Size, $dot.Alpha, $color))
    }
    foreach ($label in @{ Top = -12; Value = $nice }, @{ Top = ($h / 2 - 12); Value = ($nice / 2) }) {
        [void]$sb.Append("<TextBlock $($line.Label) Canvas.Top=`"$($label.Top)`" Text=`"$(Format-Count $label.Value 1000 10)`" FontFamily=`"{StaticResource Mono}`" FontWeight=`"Bold`" FontSize=`"19`" Foreground=`"#$color`"/>")
    }
}
# The first day, the last one and, when there is one, the day halfway, under its own point of the lines
$half = [math]::Floor($span / 2)
$marks = @(@{ Day = 0; Align = "Left"; Shift = 0 })
if ($last -gt $first) { $marks += @{ Day = $span; Align = "Right"; Shift = 90 } }
if ($span -ge 2) { $marks += @{ Day = $half; Align = "Center"; Shift = 45 } }
foreach ($mark in $marks) {
    [void]$sb.Append([string]::Format($inv, '<TextBlock Canvas.Left="{0:F2}" Canvas.Top="{1}" Width="90" TextAlignment="{2}" Text="{3}" FontFamily="{{StaticResource Mono}}" FontWeight="Medium" FontSize="19" Foreground="{{StaticResource Dim}}"/>',
        ($side + $mark.Day * $plotWidth / $span - $mark.Shift), ($h + 16), $mark.Align, $first.AddDays($mark.Day).ToString($words.Day, $culture).ToUpper()))
}

# The two totals share one row: same size for both, smaller when together they are too long for it.
$downloadsText = Format-Count $total
$starsText = Format-Count $stars
$numberSize = [math]::Min(84, [math]::Floor(84 * 404 / (66 * ($downloadsText.Length + $starsText.Length))))

# --- Build and render ---
$fontsUri = ([Uri]((Resolve-Path $Fonts).Path + "\")).AbsoluteUri
$xaml = [IO.File]::ReadAllText((Join-Path $brandDir "banner.xaml"), [Text.Encoding]::UTF8)
$values = [ordered]@{
    "@FONTS@"           = $fontsUri
    "@TAGLINE@"         = $words.Tagline
    "@FREE@"            = $words.Free
    "@OPEN@"            = $words.Open
    "@ACCOUNT@"         = $words.Account
    "@DOWNLOADS-LABEL@" = $words.Downloads
    "@STARS-LABEL@"     = $words.Stars
    "@DOWNLOADS@"       = $downloadsText
    "@STARS@"           = $starsText
    "@NUMBER@"          = $numberSize
    "@CHART@"           = $sb.ToString()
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
