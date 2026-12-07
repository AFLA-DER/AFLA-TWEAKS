# Writes crates\afla-app\licenses.txt: every Rust library built into the app for
# Windows x64, with its version and license, grouped by license (PRD 6.11).
# Run it again after changing the dependencies.
$root = Split-Path -Parent $PSScriptRoot
$meta = cargo metadata --format-version 1 --filter-platform x86_64-pc-windows-msvc --manifest-path "$root\Cargo.toml" | ConvertFrom-Json
$ours = @($meta.workspace_members)
# Only what the app really links: walk the resolved graph from the app, normal dependencies only.
$nodes = @{}
foreach ($node in $meta.resolve.nodes) { $nodes[$node.id] = $node }
$byId = @{}
foreach ($package in $meta.packages) { $byId[$package.id] = $package }
$app = ($meta.packages | Where-Object { $_.name -eq 'afla-app' }).id
$seen = @{}
$queue = New-Object System.Collections.Generic.Queue[string]
$queue.Enqueue($app)
while ($queue.Count -gt 0) {
    $id = $queue.Dequeue()
    if ($seen.ContainsKey($id)) { continue }
    $seen[$id] = $true
    foreach ($dep in $nodes[$id].deps) {
        if ($dep.dep_kinds | Where-Object { $null -eq $_.kind }) { $queue.Enqueue($dep.pkg) }
    }
}
$rows = foreach ($id in $seen.Keys) {
    if ($ours -contains $id) { continue }
    $package = $byId[$id]
    $license = if ($package.license) { $package.license } else { 'see ' + $package.license_file }
    [pscustomobject]@{ License = $license; Name = "$($package.name) $($package.version)" }
}
$lines = @(
    '# Rust libraries built into AFLA TWEAKS, by license.'
    '# Fonts: Archivo and JetBrains Mono, SIL Open Font License 1.1 (assets/fonts).'
    '# Icons: Lucide (ISC license), Simple Icons (CC0 1.0).'
    ''
)
foreach ($group in ($rows | Group-Object License | Sort-Object Name)) {
    $lines += "[$($group.Name)]"
    $lines += (($group.Group | Sort-Object Name | ForEach-Object Name) -join ', ')
    $lines += ''
}
# UTF-8 without BOM, Windows line ends: the app shows the file as it is.
[IO.File]::WriteAllLines("$root\crates\afla-app\licenses.txt", [string[]]$lines, (New-Object Text.UTF8Encoding $false))
"$($rows.Count) libraries in $(@($rows | Group-Object License).Count) licenses"
