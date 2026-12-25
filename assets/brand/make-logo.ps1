# Builds every logo file from assets/brand/logo-source.webp (red on black, 2000x1116).
# The black becomes transparent and the colour is the brand red #FF0033.
#   assets/home-logo.png  wings + "A" + name + glow (1200x720), used inside the app (intro, home, welcome, settings)
#   assets/icon-256.png   wings + "A" only, square, used by the README banner
#   assets/icon.ico       16-256 px, the window, taskbar and file icon. Up to 48 px the wings are thinner than
#                         a pixel and nothing is seen (0.4.0 looked as if it had no icon in the taskbar and in
#                         Task Manager): there it is the "A" alone, white on a red plate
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

Add-Type -AssemblyName System.Drawing

function New-Plate([single]$size, [single]$radius) {
    $corner = 2 * $radius
    $shape = [Drawing.Drawing2D.GraphicsPath]::new()
    $shape.AddArc(0, 0, $corner, $corner, 180, 90); $shape.AddArc($size - $corner, 0, $corner, $corner, 270, 90)
    $shape.AddArc($size - $corner, $size - $corner, $corner, $corner, 0, 90); $shape.AddArc(0, $size - $corner, $corner, $corner, 90, 90)
    $shape.CloseFigure()
    , $shape
}

# The "A" of the logo with full strokes, as a 32-bit bitmap the way .ico files hold it:
# every Windows program reads it, while some skip small PNG frames.
function Get-SmallFrame([int]$size) {
    $picture = [Drawing.Bitmap]::new($size, $size)
    $canvas = [Drawing.Graphics]::FromImage($picture)
    $canvas.SmoothingMode = "AntiAlias"; $canvas.PixelOffsetMode = "HighQuality"
    $canvas.FillPath([Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(255, 0, 51)), (New-Plate $size ($size * 0.22)))
    $canvas.ScaleTransform($size / 100, $size / 100)
    $white = [Drawing.Brushes]::White
    $letter = [Drawing.PointF[]]@("50,13", "90,87", "70.5,87", "50,47", "29.5,87", "10,87" | ForEach-Object { $x, $y = $_ -split ","; [Drawing.PointF]::new($x, $y) })
    $canvas.FillPolygon($white, $letter)
    $stroke = [Drawing.Drawing2D.GraphicsPath]::new()
    $stroke.AddBezier(24, 76, 40, 62, 62, 68, 80, 48)
    $stroke.AddBezier(82, 60, 66, 80, 46, 72, 30, 84)
    $stroke.CloseFigure()
    $canvas.FillPath($white, $stroke)
    $canvas.Dispose()
    $out = [IO.MemoryStream]::new(); $to = [IO.BinaryWriter]::new($out)
    $maskRow = [int][Math]::Ceiling($size / 32) * 4
    $to.Write([uint32]40); $to.Write([int]$size); $to.Write([int](2 * $size)); $to.Write([uint16]1); $to.Write([uint16]32)
    $to.Write([uint32]0); $to.Write([uint32]($size * $size * 4 + $maskRow * $size)); $to.Write([byte[]]::new(16))
    for ($y = $size - 1; $y -ge 0; $y--) {
        for ($x = 0; $x -lt $size; $x++) { $to.Write([int]$picture.GetPixel($x, $y).ToArgb()) }
    }
    $to.Write([byte[]]::new($maskRow * $size))
    , $out.ToArray()
}

$sizes = 16, 20, 24, 32, 40, 48, 64, 128, 256
$frames = foreach ($size in $sizes) {
    if ($size -le 48) { , (Get-SmallFrame $size); continue }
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
    $writer.Write([uint32]$frames[$i].Length); $writer.Write([uint32]$offset)
    $offset += $frames[$i].Length
}
foreach ($frame in $frames) { $writer.Write($frame) }
[IO.File]::WriteAllBytes((Join-Path $assetsDir "icon.ico"), $stream.ToArray())

$plate = [Drawing.Bitmap]::new(64, 64)
$canvas = [Drawing.Graphics]::FromImage($plate)
$canvas.SmoothingMode = "AntiAlias"; $canvas.InterpolationMode = "HighQualityBicubic"; $canvas.PixelOffsetMode = "HighQuality"
$canvas.FillPath([Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(17, 17, 17)), (New-Plate 64 14))
$emblem64 = [Drawing.Bitmap]::new([IO.MemoryStream]::new([byte[]]$frames[$sizes.IndexOf(64)]))
$canvas.DrawImage($emblem64, -3, -3, 70, 70)
$plate.Save((Join-Path $assetsDir "notification-icon.png"))
Write-Host "Wrote home-logo.png, icon-256.png, icon.ico and notification-icon.png"
