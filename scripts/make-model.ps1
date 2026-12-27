# Picture to finished model: makes the shape once, paints it several times, keeps the
# version whose colour tones are closest to the picture.
param(
    [Parameter(Mandatory)][string]$Picture,
    [Parameter(Mandatory)][string]$Name,
    # The engine's colours vary a lot from seed to seed; more versions take longer.
    [ValidateRange(2, 20)][int]$Versions = 4,
    # 1024 gives finer shapes, not better colours, and nearly fills 24 GB on complex objects.
    [ValidateSet('512', '1024')][string]$Quality = '512',
    [int]$Seed = 0
)
$ErrorActionPreference = 'Stop'

$Out = Join-Path (Split-Path $PSScriptRoot -Parent) 'out'
$Picture = (Resolve-Path $Picture).Path
$shape = "${Name}_shape"
$watch = [Diagnostics.Stopwatch]::StartNew()

$summary = & "$PSScriptRoot\run-engine.ps1" -Picture $Picture -OutName $shape -Quality $Quality -Seed $Seed -SaveGrid |
    ForEach-Object { if ($_ -match 'stage \d+  step|^exit=') { Write-Host $_ }; $_ } | Select-Object -Last 1
if ($summary -notmatch '^exit=0 ') { throw "making the shape failed, see $Out\$shape.log" }

$seeds = 1..($Versions - 1)
& "$PSScriptRoot\run-texture.ps1" -Picture $Picture -Shape $shape -Seeds $seeds -Quality $Quality
& "$PSScriptRoot\pick-colours.ps1" -Picture $Picture -Name $Name -Meshes (@($shape) + ($seeds | ForEach-Object { "${shape}_paint$_" }))
"total $([int]$watch.Elapsed.TotalSeconds)s"
