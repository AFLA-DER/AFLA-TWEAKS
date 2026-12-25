# Renders the strip with the version shown at the top of the release notes on GitHub:
#   readme/version.xaml -> assets/readme/version-<version>.png (2560x300, shown as wide as the page)
# The version is the one in Cargo.toml. Run it for every new version, before pushing its tag.
# Usage: powershell -STA -File assets\brand\render-version.ps1

param([string]$Fonts = (Join-Path $env:TEMP "afla-brand-fonts"))

$ErrorActionPreference = "Stop"
$brandDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$assetsDir = Split-Path -Parent $brandDir
$cargo = Join-Path (Split-Path -Parent $assetsDir) "Cargo.toml"
$version = (Select-String -Path $cargo -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value

Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase

# Same folder and file name as in render-banner.ps1.
New-Item -ItemType Directory -Force $Fonts | Out-Null
$font = Join-Path $Fonts "Archivo-125-900.ttf"
if (-not (Test-Path $font)) {
    $css = curl.exe -fsSL "https://fonts.googleapis.com/css2?family=Archivo:wdth,wght@125,900"
    $match = [regex]::Match(($css -join "`n"), "url\((https://[^)]+\.ttf)\)")
    if (-not $match.Success) { throw "No TTF found for Archivo" }
    curl.exe -fsSL $match.Groups[1].Value -o $font
}
$fontsUri = ([Uri]((Resolve-Path $Fonts).Path + "\")).AbsoluteUri

$xaml = [IO.File]::ReadAllText((Join-Path $brandDir "readme\version.xaml"), [Text.Encoding]::UTF8)
$root = [Windows.Markup.XamlReader]::Parse($xaml.Replace("@FONTS@", $fontsUri).Replace("@VERSION@", $version))
$root.Measure((New-Object Windows.Size $root.Width, $root.Height))
$root.Arrange((New-Object Windows.Rect 0, 0, $root.Width, $root.Height))
$root.UpdateLayout()
$bitmap = New-Object Windows.Media.Imaging.RenderTargetBitmap ([int]($root.Width * 2)), ([int]($root.Height * 2)), 192, 192, ([Windows.Media.PixelFormats]::Pbgra32)
$bitmap.Render($root)
$encoder = New-Object Windows.Media.Imaging.PngBitmapEncoder
$encoder.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bitmap))
$file = Join-Path $assetsDir "readme\version-$version.png"
$stream = [IO.File]::Create($file)
try { $encoder.Save($stream) } finally { $stream.Close() }
$file
