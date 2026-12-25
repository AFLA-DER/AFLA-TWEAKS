# Builds every logo file from assets/brand/logo-source.webp (red on black, 2000x1116).
# The black becomes transparent and the colour is the brand red #FF0033.
#   assets/home-logo.png  wings + "A" + name + glow (1200x720), used inside the app (intro, home, welcome, settings)
#   assets/icon-256.png   wings + "A" only, square, used by the README banner
#   assets/icon.ico       16-256 px, the window, taskbar and file icon
#   assets/notification-icon.png  64 px on a dark plate, for Windows' notifications: Windows turns
#                         the colours of a transparent icon over when it finds it hard to read there
# Needs ffmpeg on the PATH. Usage: powershell -File assets\brand\make-logo.ps1

$ErrorActionPreference = "Stop"
$brandDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$assetsDir = Split-Path -Parent $brandDir
$source = Join-Path $brandDir "logo-source.webp"
$alpha = "format=rgba,geq=r='255':g='0':b='51':a='r(X,Y)'"

function Invoke-Ffmpeg([string]$filter, [string]$out) {
    ffmpeg -y -loglevel error -i $source -vf $filter $out
    if ($LASTEXITCODE -ne 0) { throw "ffmpeg failed for $out" }
}

# Wide margins and a blurred copy underneath: the red glow is part of the picture.
$glow = "crop=1200:720:400:165,$alpha,split[a][b];[b]gblur=sigma=26,colorchannelmixer=aa=0.8[g];[g][a]overlay=format=auto"
ffmpeg -y -loglevel error -i $source -filter_complex $glow (Join-Path $assetsDir "home-logo.png")
if ($LASTEXITCODE -ne 0) { throw "ffmpeg failed for home-logo.png" }

$emblem = "crop=880:440:560:245,$alpha,pad=880:880:0:220:color=black@0"
$icon256 = Join-Path $assetsDir "icon-256.png"
Invoke-Ffmpeg "$emblem,scale=256:256:flags=lanczos" $icon256

$sizes = 16, 32, 48, 64, 128, 256
$pngs = foreach ($size in $sizes) {
    $path = Join-Path $env:TEMP "afla-icon-$size.png"
    Invoke-Ffmpeg "$emblem,scale=${size}:${size}:flags=lanczos" $path
    , [IO.File]::ReadAllBytes($path)
}
$stream = [IO.MemoryStream]::new()
$writer = [IO.BinaryWriter]::new($stream)
$writer.Write([uint16]0); $writer.Write([uint16]1); $writer.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $dim = if ($sizes[$i] -ge 256) { 0 } else { $sizes[$i] }
    $writer.Write([byte]$dim); $writer.Write([byte]$dim); $writer.Write([byte]0); $writer.Write([byte]0)
    $writer.Write([uint16]1); $writer.Write([uint16]32)
    $writer.Write([uint32]$pngs[$i].Length); $writer.Write([uint32]$offset)
    $offset += $pngs[$i].Length
}
foreach ($png in $pngs) { $writer.Write($png) }
[IO.File]::WriteAllBytes((Join-Path $assetsDir "icon.ico"), $stream.ToArray())

Add-Type -AssemblyName System.Drawing
$plate = [Drawing.Bitmap]::new(64, 64)
$canvas = [Drawing.Graphics]::FromImage($plate)
$canvas.SmoothingMode = "AntiAlias"; $canvas.InterpolationMode = "HighQualityBicubic"; $canvas.PixelOffsetMode = "HighQuality"
$corner = 28
$shape = [Drawing.Drawing2D.GraphicsPath]::new()
$shape.AddArc(0, 0, $corner, $corner, 180, 90); $shape.AddArc(64 - $corner, 0, $corner, $corner, 270, 90)
$shape.AddArc(64 - $corner, 64 - $corner, $corner, $corner, 0, 90); $shape.AddArc(0, 64 - $corner, $corner, $corner, 90, 90)
$shape.CloseFigure()
$canvas.FillPath([Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(17, 17, 17)), $shape)
$emblem64 = [Drawing.Bitmap]::new([IO.MemoryStream]::new([byte[]]$pngs[$sizes.IndexOf(64)]))
$canvas.DrawImage($emblem64, -3, -3, 70, 70)
$plate.Save((Join-Path $assetsDir "notification-icon.png"))
Write-Host "Wrote home-logo.png, icon-256.png, icon.ico and notification-icon.png"
