# Updates a stats.json (default: assets/brand/stats.json) with the repository's GitHub stars and total release downloads.
# Downloads = sum of download_count of every release asset ending in .exe, .msi or .zip.
# The file keeps one point per day (Italian time) with both totals: each run replaces the point of the
# current day, so a finished day keeps what its last run read. null = nobody read that number on that day.
# Until 0.4.1 the file had one point per week for the downloads and a single number for the stars. The first
# run that finds it that way converts it: it joins the points already in assets/brand/stats.json, keeps the
# weekly downloads on their own day and reads from GitHub the day each star was given.
# Runs in GitHub Actions (.github/workflows/stats.yml); can also be run by hand.
# Usage: powershell -File assets\brand\update-stats.ps1 -Repo OWNER/REPO [-StatsFile path]

param(
    [string]$Repo = $env:GITHUB_REPOSITORY,
    [string]$StatsFile = ""  # default: assets/brand/stats.json
)

$ErrorActionPreference = "Stop"
if (-not $Repo) { throw "Pass -Repo OWNER/REPO" }

$brandDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$seedFile = Join-Path $brandDir "stats.json"
if (-not $StatsFile) { $StatsFile = $seedFile }

$headers = @{ "User-Agent" = "afla-tweaks-stats"; "Accept" = "application/vnd.github+json" }
if ($env:GH_TOKEN) { $headers["Authorization"] = "Bearer $env:GH_TOKEN" }

# The day changes at midnight in Italy, summer time included, wherever this runs.
function Get-ItalianTime([datetime]$time) {
    [TimeZoneInfo]::ConvertTimeBySystemTimeZoneId($time.ToUniversalTime(), "W. Europe Standard Time")
}

# Adds the points of a stats file, old format or new, to $days (date -> downloads and stars).
function Add-Days($stats, $days) {
    foreach ($entry in @($stats.days | Where-Object { $_ })) {
        $days[$entry.date] = @{ downloads = $entry.downloads; stars = $entry.stars }
    }
    foreach ($entry in @($stats.downloads | Where-Object { $_ })) {
        if (-not $days.ContainsKey($entry.date)) { $days[$entry.date] = @{ downloads = $null; stars = $null } }
        $days[$entry.date].downloads = $entry.total
    }
}

$repoInfo = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo" -Headers $headers
$stars = [long]$repoInfo.stargazers_count

$total = [long]0
$page = 1
do {
    # Two steps: in Windows PowerShell @(Invoke-RestMethod ...) holds the whole list as a single item.
    $releases = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases?per_page=100&page=$page" -Headers $headers
    $releases = @($releases | Where-Object { $_ })
    foreach ($release in $releases) {
        foreach ($asset in $release.assets) {
            if ($asset.name -match '\.(exe|msi|zip)$') { $total += [long]$asset.download_count }
        }
    }
    $page++
} while ($releases.Count -eq 100)

$now = Get-ItalianTime ([datetime]::UtcNow)
$today = $now.ToString("yyyy-MM-dd")
$stats = Get-Content -Raw $StatsFile | ConvertFrom-Json
$days = @{}
$weekly = $null -eq $stats.days
if ($weekly) { Add-Days (Get-Content -Raw $seedFile | ConvertFrom-Json) $days }
Add-Days $stats $days

if ($weekly) {
    # The old file starts with a zero from before the repository existed: the days begin with the repository.
    $created = (Get-ItalianTime ([datetime]$repoInfo.created_at)).ToString("yyyy-MM-dd")
    @($days.Keys | Where-Object { $_ -lt $created }) | ForEach-Object { $days.Remove($_) }

    # GitHub shows who starred, and when, only to the repository's admins and collaborators (since July 2026).
    # Without that right the past days keep the stars found in the files. Only the count per day is saved.
    try {
        $given = @()
        $page = 1
        $starHeaders = $headers.Clone()
        $starHeaders["Accept"] = "application/vnd.github.star+json"
        do {
            $answer = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/stargazers?per_page=100&page=$page" -Headers $starHeaders
            $answer = @($answer | Where-Object { $_ })
            $given += @($answer | ForEach-Object { (Get-ItalianTime ([datetime]$_.starred_at)).ToString("yyyy-MM-dd") })
            $page++
        } while ($answer.Count -eq 100)
        if ($given.Count -ne $stars) { throw "$($given.Count) dates for $stars stars" }

        $first = @($days.Keys) + $given | Sort-Object | Select-Object -First 1
        if ($first) {
            for ($day = [datetime]$first; $day -lt $now.Date; $day = $day.AddDays(1)) {
                $date = $day.ToString("yyyy-MM-dd")
                if (-not $days.ContainsKey($date)) { $days[$date] = @{ downloads = $null; stars = $null } }
                $days[$date].stars = @($given | Where-Object { $_ -le $date }).Count
            }
        }
    } catch {
        Write-Output "No dates for the stars: $($_.Exception.Message)"
    }
}

$days[$today] = @{ downloads = $total; stars = $stars }

# One day per line, so that a change is easy to read.
$lines = $days.Keys | Sort-Object | ForEach-Object {
    $downloads = if ($null -eq $days[$_].downloads) { "null" } else { [long]$days[$_].downloads }
    $starred = if ($null -eq $days[$_].stars) { "null" } else { [long]$days[$_].stars }
    "    { `"date`": `"$_`", `"downloads`": $downloads, `"stars`": $starred }"
}
$json = "{`n  `"updated`": `"$($now.ToString('yyyy-MM-dd HH:mm'))`",`n  `"days`": [`n$($lines -join ",`n")`n  ]`n}`n"
[IO.File]::WriteAllText($StatsFile, $json, (New-Object Text.UTF8Encoding $false))

Write-Output "Stars: $stars, downloads: $total"
