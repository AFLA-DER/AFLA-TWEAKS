# Updates a stats.json (default: assets/brand/stats.json) with the repository's GitHub stars and total release downloads.
# Downloads = sum of download_count of every release asset ending in .exe, .msi or .zip.
# The chart keeps one point per week (Monday to Sunday, Italian time): each run replaces the point of the
# current week, so the last point is always today's total.
# Runs every hour in GitHub Actions (.github/workflows/stats.yml); can also be run by hand.
# Usage: powershell -File assets\brand\update-stats.ps1 -Repo OWNER/REPO [-StatsFile path]

param(
    [string]$Repo = $env:GITHUB_REPOSITORY,
    [string]$StatsFile = ""  # default: assets/brand/stats.json
)

$ErrorActionPreference = "Stop"
if (-not $Repo) { throw "Pass -Repo OWNER/REPO" }

$brandDir = Split-Path -Parent $MyInvocation.MyCommand.Path
if (-not $StatsFile) { $StatsFile = Join-Path $brandDir "stats.json" }

$headers = @{ "User-Agent" = "afla-tweaks-stats"; "Accept" = "application/vnd.github+json" }
if ($env:GH_TOKEN) { $headers["Authorization"] = "Bearer $env:GH_TOKEN" }

$repoInfo = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo" -Headers $headers
$stars = [int]$repoInfo.stargazers_count

$total = 0
$page = 1
do {
    $releases = @(Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases?per_page=100&page=$page" -Headers $headers)
    foreach ($release in $releases) {
        foreach ($asset in $release.assets) {
            if ($asset.name -match '\.(exe|msi|zip)$') { $total += [int]$asset.download_count }
        }
    }
    $page++
} while ($releases.Count -eq 100)

$stats = Get-Content -Raw $statsFile | ConvertFrom-Json
$entries = @($stats.downloads | Where-Object { $_ })
# The day changes at midnight in Italy, summer time included, wherever this runs.
$now = [TimeZoneInfo]::ConvertTimeBySystemTimeZoneId([DateTime]::UtcNow, "W. Europe Standard Time").Date
$today = $now.ToString("yyyy-MM-dd")
$weekStart = $now.AddDays(-(([int]$now.DayOfWeek + 6) % 7)).ToString("yyyy-MM-dd")
$entries = @($entries | Where-Object { $_.date -lt $weekStart })
$entries += [pscustomobject]@{ date = $today; total = $total }
$entries = @($entries | Select-Object -Last 104)

$json = ConvertTo-Json -InputObject ([ordered]@{ stars = $stars; downloads = $entries }) -Depth 4
[IO.File]::WriteAllText($statsFile, $json + "`n", (New-Object Text.UTF8Encoding $false))

Write-Output "Stars: $stars, downloads: $total"
