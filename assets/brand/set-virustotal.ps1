# Puts the VirusTotal scan of a published version in the two READMEs, always with the hash of the
# file that people download: GitHub builds it, so no file built on this PC has the same one.
#   1. Without a screenshot it downloads the setup file from the release, a draft too, checks it
#      against the .sha256 next to it and says where to upload it.
#   2. With the report's screenshot and numbers it checks the file again and writes the picture,
#      the version, the date, the result, the SHA-256 and the links in README.md and README.it.md.
# Nothing is uploaded, committed or published.
# Usage: powershell -File assets\brand\set-virustotal.ps1 -Version 0.5.0
#        powershell -File assets\brand\set-virustotal.ps1 -Version 0.5.0 -Screenshot C:\shot.png -Found 0 -Engines 66

param(
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
    [string]$Screenshot,
    [int]$Found = -1,
    [int]$Engines = 0,
    # The folder with the release's files, downloaded when they are missing.
    [string]$Folder = (Join-Path $env:TEMP "afla-release-$Version"),
    [datetime]$Date = (Get-Date)
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$name = "AFLA-TWEAKS-setup.exe"
$sum = "AFLA-TWEAKS-$Version-setup.exe.sha256"
$file = Join-Path $Folder $name
# Downloaded every time: a tag built again has another file under the same name.
if (-not $PSBoundParameters.ContainsKey("Folder")) {
    New-Item -ItemType Directory -Force $Folder | Out-Null
    gh release download "v$Version" --repo AFLA-DER/AFLA-TWEAKS --dir $Folder --clobber --pattern $name --pattern $sum
    if ($LASTEXITCODE -ne 0) { throw "The release v$Version can't be downloaded" }
}
$hash = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
$said = ((Get-Content (Join-Path $Folder $sum) -Raw).Trim() -split '\s+')[0].ToLower()
if ($hash -ne $said) { throw "The file's SHA-256 is $hash, the release says $said" }
$report = "https://www.virustotal.com/gui/file/$hash"

if (-not $Screenshot) {
    "File:   $file"
    "Hash:   $hash"
    "Upload it on https://www.virustotal.com, then take the screenshot from:"
    "        $report"
    return
}
if ($Found -lt 0 -or $Engines -le 0 -or $Found -gt $Engines) { throw "Give the report's numbers: -Found 0 -Engines 66" }
if (-not (Test-Path $Screenshot)) { throw "Missing $Screenshot" }

$texts = @(
    @{
        File = "README.md"; Culture = "en-GB"; Next = "^A scan says"
        Alt = "VirusTotal report of AFLA TWEAKS ${Version}: $Found detections out of $Engines."
        Rows = "Version", "Scanned on", "Result", "Report"
        Result = "$Found detections out of $Engines"; Open = "Open it on VirusTotal"
    },
    @{
        File = "README.it.md"; Culture = "it-IT"; Next = "^Una scansione dice"
        Alt = "Rapporto di VirusTotal su AFLA TWEAKS ${Version}: $Found segnalazioni su $Engines."
        Rows = "Versione", "Data della scansione", "Risultato", "Rapporto"
        Result = "$Found segnalazioni su $Engines"; Open = "Aprilo su VirusTotal"
    }
)
$utf8 = New-Object Text.UTF8Encoding $false
$written = foreach ($text in $texts) {
    $path = Join-Path $root $text.File
    $old = [IO.File]::ReadAllText($path)
    $line = if ($old.Contains("`r`n")) { "`r`n" } else { "`n" }
    $day = $Date.ToString("d MMMM yyyy", [Globalization.CultureInfo]$text.Culture)
    $new = @(
        "<p align=`"center`">"
        "  <a href=`"$report`"><img src=`"assets/readme/virustotal.png`" width=`"700`" alt=`"$($text.Alt)`"></a>"
        "</p>"
        ""
        "| $($text.Rows[0]) | $Version |"
        "|---|---|"
        "| **$($text.Rows[1])** | $day |"
        "| **$($text.Rows[2])** | $($text.Result) |"
        "| **SHA-256** | ``$hash`` |"
        "| **$($text.Rows[3])** | [$($text.Open)]($report) |"
        ""
        ""
    ) -join $line
    # From the section's title to the sentence under the table.
    $section = New-Object Text.RegularExpressions.Regex "(?ms)(^### [^\r\n]*VirusTotal[^\r\n]*\r?\n\r?\n).*?(?=$($text.Next))"
    if ($section.Matches($old).Count -ne 1) { throw "The VirusTotal section of $($text.File) isn't where it was" }
    $put = [Text.RegularExpressions.MatchEvaluator] { param($m) $m.Groups[1].Value + $new }
    @{ Path = $path; Text = $section.Replace($old, $put) }
}
foreach ($one in $written) { [IO.File]::WriteAllText($one.Path, $one.Text, $utf8) }
$picture = Join-Path $root "assets\readme\virustotal.png"
if ((Resolve-Path $Screenshot).Path -ne $picture) { Copy-Item $Screenshot $picture }
"READMEs and picture updated. The picture must show this hash: $hash"
