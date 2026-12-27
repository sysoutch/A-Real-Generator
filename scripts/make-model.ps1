# A sentence or any picture to a finished model: cuts the object out, makes the shape once,
# paints it several times, keeps the version whose colour tones are closest to the picture.
#   make-model.ps1 -Prompt "an old brass lantern" -Name lantern
#   make-model.ps1 -Picture C:\photos\lantern.jpg -Name lantern
[CmdletBinding(DefaultParameterSetName = 'Picture')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Prompt')][string]$Prompt,
    [Parameter(Mandatory, ParameterSetName = 'Picture')][string]$Picture,
    # Plain letters only: the engines cannot open other file names.
    [Parameter(Mandatory)][ValidatePattern('^[A-Za-z0-9_-]+$')][string]$Name,
    # The engine's colours vary a lot from seed to seed; more versions take longer.
    [ValidateRange(2, 20)][int]$Versions = 4,
    # 1024 gives finer shapes, not better colours, and nearly fills 24 GB on complex objects.
    [ValidateSet('512', '1024')][string]$Quality = '512',
    [int]$Seed = 0
)
$ErrorActionPreference = 'Stop'

$Root = Split-Path $PSScriptRoot -Parent
$Out = Join-Path $Root 'out'
$shape = "${Name}_shape"
$object = Join-Path $Out "${Name}_object.png"
$watch = [Diagnostics.Stopwatch]::StartNew()

if ($Prompt) {
    & "$PSScriptRoot\make-picture.ps1" -Prompt $Prompt -Name $Name -Seed $Seed
    $Picture = Join-Path $Out "${Name}_picture.png"
}
$Picture = (Resolve-Path -LiteralPath $Picture).Path

& "$Root\target\release\cutout.exe" "$Root\models\cutout\birefnet_fp16.onnx" $Picture $object
if ($LASTEXITCODE -ne 0) { throw 'cutting out the object failed' }

$summary = & "$PSScriptRoot\run-engine.ps1" -Picture $object -OutName $shape -Quality $Quality -Seed $Seed -SaveGrid |
    ForEach-Object { if ($_ -match 'stage \d+  step|^exit=') { Write-Host $_ }; $_ } | Select-Object -Last 1
if ($summary -notmatch '^exit=0 ') { throw "making the shape failed, see $Out\$shape.log" }

$seeds = 1..($Versions - 1)
& "$PSScriptRoot\run-texture.ps1" -Picture $object -Shape $shape -Seeds $seeds -Quality $Quality
& "$PSScriptRoot\pick-colours.ps1" -Picture $object -Name $Name -Meshes (@($shape) + ($seeds | ForEach-Object { "${shape}_paint$_" }))
"total $([int]$watch.Elapsed.TotalSeconds)s"
