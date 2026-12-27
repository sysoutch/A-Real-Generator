# Paints an existing shape again with other seeds. The shape itself stays as it is.
# Needs a mesh and grid made by run-engine.ps1 -SaveGrid.
param(
    [Parameter(Mandatory)][string]$Picture,
    [Parameter(Mandatory)][string]$Shape,
    [Parameter(Mandatory)][int[]]$Seeds,
    [ValidateSet('512', '1024')][string]$Quality = '512'
)
$ErrorActionPreference = 'Stop'

$Root = Split-Path $PSScriptRoot -Parent
$Build = Join-Path $Root 'vendor\trellis-ggml\build'
$Out = Join-Path $Root 'out'
$env:PATH = "$Build;$Build\bin;$env:PATH"

foreach ($seed in $Seeds) {
    $name = "${Shape}_paint$seed"
    $watch = [Diagnostics.Stopwatch]::StartNew()
    & "$Build\examples\t2_texture.exe" --models-dir (Join-Path $Root 'models\trellis') `
        --input $Picture --mesh "$Out\$Shape.t2mesh" --grid "$Out\$Shape.t2grid" `
        --out-mesh "$Out\$name.t2mesh" --quality $Quality --seed $seed *> "$Out\$name.log"
    if ($LASTEXITCODE -ne 0) { throw "painting $name failed, see $Out\$name.log" }
    "$name $([int]$watch.Elapsed.TotalSeconds)s"
}
