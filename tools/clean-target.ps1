# Frees disk space in target\ without losing what the other scripts and the test sessions need.
# It deletes only the folders that cargo or the editor rebuild on their own:
#   debug, release (cargo build), flycheck0 (Zed's check), readme-shots (README screenshot data).
# It keeps target\afla-proof (saved test evidence) and target\measure (used by tools\measure.ps1).
#
# Examples:
#   .\tools\clean-target.ps1            # show the sizes, then delete
#   .\tools\clean-target.ps1 -DryRun    # show the sizes only
param([switch]$DryRun)

$target = Join-Path (Split-Path $PSScriptRoot -Parent) "target"
$folders = "debug", "release", "flycheck0", "readme-shots"
$before = (Get-PSDrive C).Free

foreach ($name in $folders) {
    $path = Join-Path $target $name
    if (-not (Test-Path -LiteralPath $path)) { continue }
    $bytes = (Get-ChildItem -LiteralPath $path -Recurse -Force -File -ErrorAction SilentlyContinue |
        Measure-Object Length -Sum).Sum
    "{0,-14} {1,8:N2} GB" -f $name, ($bytes / 1GB)
    if (-not $DryRun) { Remove-Item -LiteralPath $path -Recurse -Force -Confirm:$false }
}

if (-not $DryRun) {
    "Freed on C: {0:N2} GB (cargo uses hard links, so this can be less than the sum above)" -f (((Get-PSDrive C).Free - $before) / 1GB)
}
