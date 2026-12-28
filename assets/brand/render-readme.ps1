# Renders the README graphics with WPF, built into Windows, from the XAML files in assets/brand/readme:
#   shot.xaml     -> assets/readme/<lang>-home.png (with a header, 1280x888) and <lang>-base.png, -pro.png
#                    (without, 1280x822: they are shown two per row, and the README puts
#                    their captions under them as text); screenshots from assets/brand/shots in an app panel
#                 -> assets/readme/<lang>-base-vs-pro.svg (the animated Base / Pro slider, both screenshots inside)
#   card.xaml     -> assets/readme/<lang>-discord.png, <lang>-kofi.png (820x224, shown 410 wide)
#   download.xaml -> assets/readme/<lang>-download.png (600x112, shown 300 wide)
#   (no XAML)     -> assets/readme/name.svg (the name in #FF0033, as shapes: GitHub drops the color of README text)
#   social.xaml   -> assets/brand/social-preview.png (1280x640, upload by hand in the repository settings)
# <lang> is en (README.md) or it (README.it.md).
# The screenshots come from the debug build with test data (profile "Alex"), so they hold no personal data.
# The banner with the numbers has its own script: render-banner.ps1.
# Usage: powershell -STA -File assets\brand\render-readme.ps1

param([string]$Fonts = (Join-Path $env:TEMP "afla-brand-fonts"))

$ErrorActionPreference = "Stop"
$brandDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$assetsDir = Split-Path -Parent $brandDir
$xamlDir = Join-Path $brandDir "readme"
$shotsDir = Join-Path $brandDir "shots"
$outDir = Join-Path $assetsDir "readme"

if ([Threading.Thread]::CurrentThread.ApartmentState -ne "STA") {
    powershell -NoProfile -STA -File $MyInvocation.MyCommand.Path -Fonts $Fonts
    exit $LASTEXITCODE
}

Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase

# --- Fonts: static instances, file name -> Google Fonts css2 family spec (same folder as render-banner.ps1) ---
$fontSpecs = [ordered]@{
    "Archivo-125-900" = "Archivo:wdth,wght@125,900"
    "Archivo-100-400" = "Archivo:wdth,wght@100,400"
    "Archivo-100-500" = "Archivo:wdth,wght@100,500"
    "Archivo-100-600" = "Archivo:wdth,wght@100,600"
    "Archivo-100-700" = "Archivo:wdth,wght@100,700"
    "JBMono-500"      = "JetBrains+Mono:wght@500"
    "JBMono-700"      = "JetBrains+Mono:wght@700"
}
New-Item -ItemType Directory -Force $Fonts, $outDir | Out-Null
foreach ($name in $fontSpecs.Keys) {
    $file = Join-Path $Fonts "$name.ttf"
    if (Test-Path $file) { continue }
    $css = curl.exe -fsSL "https://fonts.googleapis.com/css2?family=$($fontSpecs[$name])"
    $match = [regex]::Match(($css -join "`n"), "url\((https://[^)]+\.ttf)\)")
    if (-not $match.Success) { throw "No TTF found for $name" }
    curl.exe -fsSL $match.Groups[1].Value -o $file
}
$fontsUri = ([Uri]((Resolve-Path $Fonts).Path + "\")).AbsoluteUri

function Get-Bitmap([string]$path) {
    $image = New-Object Windows.Media.Imaging.BitmapImage
    $image.BeginInit()
    $image.CacheOption = [Windows.Media.Imaging.BitmapCacheOption]::OnLoad
    $image.UriSource = [Uri]$path
    $image.EndInit()
    $image
}

# SVG path data packs numbers and arc flags together (".07.07", "0 00-4.8"); WPF needs them apart.
function Format-PathData([string]$d) {
    $out = New-Object Text.StringBuilder
    $i = 0; $cmd = ""; $arg = 0
    while ($i -lt $d.Length) {
        $c = $d[$i]
        if ($c -match "[A-Za-z]") { $cmd = $c; $arg = 0; [void]$out.Append(" $c "); $i++; continue }
        if ($c -match "[\s,]") { $i++; continue }
        if ($cmd -match "^[aA]$" -and (($arg % 7) -eq 3 -or ($arg % 7) -eq 4)) {
            [void]$out.Append("$c "); $i++; $arg++; continue
        }
        $m = [regex]::Match($d.Substring($i), "^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?")
        if (-not $m.Success) { throw "Bad path data at $i" }
        [void]$out.Append("$($m.Value) "); $i += $m.Length; $arg++
    }
    $out.ToString().Trim()
}

# Loads a XAML file, fills its @KEY@ placeholders and lays it out at its own size.
function New-Visual([string]$file, [hashtable]$values) {
    $xaml = [IO.File]::ReadAllText((Join-Path $xamlDir $file), [Text.Encoding]::UTF8).Replace("@FONTS@", $fontsUri)
    foreach ($key in $values.Keys) { $xaml = $xaml.Replace("@$key@", $values[$key]) }
    $root = [Windows.Markup.XamlReader]::Parse($xaml)
    $root
}

function Save-Visual($root, [double]$scale, [string]$path, [string]$flatten = "") {
    $w = $root.Width; $h = $root.Height
    $root.Measure((New-Object Windows.Size $w, $h))
    $root.Arrange((New-Object Windows.Rect 0, 0, $w, $h))
    $root.UpdateLayout()
    $bitmap = New-Object Windows.Media.Imaging.RenderTargetBitmap ([int]($w * $scale)), ([int]($h * $scale)), (96 * $scale), (96 * $scale), ([Windows.Media.PixelFormats]::Pbgra32)
    if ($flatten) {
        # JPEG has no transparency: paint the corners with the panel color first.
        $layer = New-Object Windows.Media.DrawingVisual
        $dc = $layer.RenderOpen()
        $dc.DrawRectangle((New-Object Windows.Media.SolidColorBrush ([Windows.Media.ColorConverter]::ConvertFromString($flatten))), $null, (New-Object Windows.Rect 0, 0, $w, $h))
        $dc.Close()
        $bitmap.Render($layer)
    }
    $bitmap.Render($root)
    $encoder = if ($path.EndsWith(".jpg")) {
        $jpeg = New-Object Windows.Media.Imaging.JpegBitmapEncoder
        $jpeg.QualityLevel = 88
        $jpeg
    } else { New-Object Windows.Media.Imaging.PngBitmapEncoder }
    $encoder.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bitmap))
    $stream = [IO.File]::Create($path)
    try { $encoder.Save($stream) } finally { $stream.Close() }
}

# A screenshot panel; without a tag it has no header.
function New-Shot([string]$shot, [string]$tag = "", [string]$title = "", [string]$note = "", [string]$align = "Left") {
    $values = if ($tag) {
        @{ TAG = $tag; TITLE = $title; NOTE = $note; ALIGN = $align; HEADER = "Visible"; HEIGHT = "888"; TOP = "27"; HEAD = "48"; GAP = "22" }
    } else {
        @{ TAG = ""; TITLE = ""; NOTE = ""; ALIGN = $align; HEADER = "Collapsed"; HEIGHT = "822"; TOP = "31"; HEAD = "0"; GAP = "0" }
    }
    $root = New-Visual "shot.xaml" $values
    $brush = New-Object Windows.Media.ImageBrush (Get-Bitmap (Join-Path $shotsDir "$shot.png"))
    $brush.Stretch = [Windows.Media.Stretch]::Fill
    $root.FindName("Shot").Fill = $brush
    $root
}

# --- Texts per language ---
$text = @{
    en = @{
        base = "For new users"; pro = "For experts"
        home = @("Home", "Search, notifications and what is active")
        download = "Download for Windows 11"
        discord = @("Need a hand?", "Ask anything on the Discord server.")
        kofi = @('<Run Text="Support "/><Run Text="AFLA TWEAKS" Foreground="#FF0033"/>', "It's free. Ko-fi keeps it going.")
        svgTitle = "AFLA TWEAKS: Base mode compared with Pro mode"
        svgDesc = "The Tweaks page in Base mode, for new users, and in Pro mode, for experts. A divider moves between them: Pro shows more tweaks and the registry value under each one."
    }
    it = @{
        base = "Per chi inizia"; pro = "Per gli esperti"
        home = @("Home", "Ricerca, notifiche e cosa è attivo")
        download = "Scarica per Windows 11"
        discord = @("Serve una mano?", "Chiedi pure sul server Discord.")
        kofi = @('<Run Text="Sostieni "/><Run Text="AFLA TWEAKS" Foreground="#FF0033"/>', "È gratis. Ko-fi lo tiene in vita.")
        svgTitle = "AFLA TWEAKS: la modalità Base a confronto con la modalità Pro"
        svgDesc = "La pagina Tweak in modalità Base, per chi inizia, e in modalità Pro, per gli esperti. Un divisore scorre tra le due: Pro mostra più tweak e il valore di registro sotto ognuno."
    }
}

$discordIcon = Format-PathData ((Get-Content -Raw (Join-Path $assetsDir "icons\discord.svg")) -replace '(?s).*\sd="([^"]+)".*', '$1')
$heartIcon = "M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z"
$red = New-Object Windows.Media.SolidColorBrush ([Windows.Media.ColorConverter]::ConvertFromString("#FF0033"))

foreach ($lang in "en", "it") {
    $t = $text[$lang]

    Save-Visual (New-Shot "$lang-pro-home" "PRO" $t.home[0] $t.home[1]) 1 (Join-Path $outDir "$lang-home.png")

    # Base / Pro: stills for the README, JPEG copies with the header for the slider
    $jpegs = @{}
    foreach ($mode in "base", "pro") {
        Save-Visual (New-Shot "$lang-$mode-optimize") 1 (Join-Path $outDir "$lang-$mode.png")
        $align = if ($mode -eq "base") { "Left" } else { "Right" }
        $visual = New-Shot "$lang-$mode-optimize" $mode.ToUpper() $t[$mode] "" $align
        $jpg = Join-Path $env:TEMP "afla-readme-$lang-$mode.jpg"
        Save-Visual $visual 1 $jpg "#19191B"
        $jpegs[$mode] = [Convert]::ToBase64String([IO.File]::ReadAllBytes($jpg))
        Remove-Item $jpg
    }
    $svg = [IO.File]::ReadAllText((Join-Path $xamlDir "slider.svg"), [Text.Encoding]::UTF8)
    $svg = $svg.Replace("@TITLE@", $t.svgTitle).Replace("@DESC@", $t.svgDesc).Replace("@BASE@", $jpegs.base).Replace("@PRO@", $jpegs.pro)
    [IO.File]::WriteAllText((Join-Path $outDir "$lang-base-vs-pro.svg"), $svg, (New-Object Text.UTF8Encoding $false))

    $card = New-Visual "card.xaml" @{ TITLE = $t.discord[0]; TEXT = $t.discord[1]; ICON = $discordIcon }
    $card.FindName("Icon").Fill = $red
    Save-Visual $card 2 (Join-Path $outDir "$lang-discord.png")

    $card = New-Visual "card.xaml" @{ TITLE = $t.kofi[0]; TEXT = $t.kofi[1]; ICON = $heartIcon }
    $icon = $card.FindName("Icon")
    $icon.Stroke = $red; $icon.StrokeThickness = 2
    $icon.StrokeLineJoin = "Round"; $icon.StrokeStartLineCap = "Round"; $icon.StrokeEndLineCap = "Round"
    Save-Visual $card 2 (Join-Path $outDir "$lang-kofi.png")

    Save-Visual (New-Visual "download.xaml" @{ TEXT = $t.download }) 2 (Join-Path $outDir "$lang-download.png")
}

# The name for the README's sentences, in the banner's typeface; the picture ends where the letters end.
$typeface = New-Object Windows.Media.Typeface (New-Object Windows.Media.FontFamily "$fontsUri#Archivo Expanded"), "Normal", "Black", "Normal"
$name = New-Object Windows.Media.FormattedText "AFLA TWEAKS", ([Globalization.CultureInfo]::InvariantCulture), "LeftToRight", $typeface, 100, $red, 1
$shape = $name.BuildGeometry((New-Object Windows.Point 0, 0)).GetOutlinedPathGeometry()
$box = $shape.Bounds
$shape.Transform = New-Object Windows.Media.TranslateTransform (-$box.X), (-$box.Y)
$data = [Windows.Media.PathGeometry]::CreateFromGeometry($shape.GetFlattenedPathGeometry(0.1, "Absolute")).ToString([Globalization.CultureInfo]::InvariantCulture)
$data = [regex]::Replace($data, "\d+\.\d+", { param($m) [math]::Round([double]::Parse($m.Value, [Globalization.CultureInfo]::InvariantCulture), 1).ToString([Globalization.CultureInfo]::InvariantCulture) })
$rule = if ($data.StartsWith("F1")) { "nonzero" } else { "evenodd" }
$size = "{0} {1}" -f [math]::Ceiling($box.Width), [math]::Ceiling($box.Height)
$svg = "<svg xmlns=`"http://www.w3.org/2000/svg`" viewBox=`"0 0 $size`" role=`"img`" aria-label=`"AFLA TWEAKS`"><path fill=`"#FF0033`" fill-rule=`"$rule`" d=`"$($data -replace '^F1\s*')`"/></svg>`n"
[IO.File]::WriteAllText((Join-Path $outDir "name.svg"), $svg, (New-Object Text.UTF8Encoding $false))

$social = New-Visual "social.xaml" @{}
$social.FindName("Logo").Source = Get-Bitmap (Join-Path $assetsDir "icon-256.png")
Save-Visual $social 1 (Join-Path $brandDir "social-preview.png")

Get-ChildItem $outDir, (Join-Path $brandDir "social-preview.png") | ForEach-Object { "{0,-28} {1,8:N0} KB" -f $_.Name, ($_.Length / 1KB) }
