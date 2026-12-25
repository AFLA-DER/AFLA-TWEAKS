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
# AFLA TWEAKS' own license first, in full (the LICENSE file at the repository root).
$gpl = (Get-Content -Raw -Encoding UTF8 (Join-Path $root 'LICENSE')).TrimEnd() -split "`r?`n"
$lines = @('# AFLA TWEAKS is licensed under the GNU General Public License v3.', '') + $gpl + @('')
$lines += @(
    '# Rust libraries built into AFLA TWEAKS, by license.'
    '# Fonts: Archivo, JetBrains Mono and OpenDyslexic, SIL Open Font License 1.1 (assets/fonts).'
    '# Icons: Lucide (ISC license), Simple Icons (CC0 1.0).'
    ''
)
foreach ($group in ($rows | Group-Object License | Sort-Object Name)) {
    $lines += "[$($group.Name)]"
    $lines += (($group.Group | Sort-Object Name | ForEach-Object Name) -join ', ')
    $lines += ''
}
# Full texts of the two licenses most libraries use (the Apache text is the one serde ships).
$serde = $meta.packages | Where-Object { $_.name -eq 'serde' } | Select-Object -First 1
$apache = (Get-Content -Raw -Encoding UTF8 (Join-Path (Split-Path $serde.manifest_path) 'LICENSE-APACHE')).TrimEnd() -split "`r?`n"
$lines += '# Full license texts. Each library keeps the copyright of its own authors.'
$lines += ''
$lines += '[MIT License]'
$lines += @(
    'Copyright (c) the authors of each library listed above'
    ''
    'Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:'
    ''
    'The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.'
    ''
    'THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.'
    ''
)
$lines += '[Apache License 2.0]'
$lines += $apache
$lines += ''
# UTF-8 without BOM, Windows line ends: the app shows the file as it is.
[IO.File]::WriteAllLines("$root\crates\afla-app\licenses.txt", [string[]]$lines, (New-Object Text.UTF8Encoding $false))
"$($rows.Count) libraries in $(@($rows | Group-Object License).Count) licenses"
