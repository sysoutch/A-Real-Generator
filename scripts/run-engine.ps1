# Runs the 3D engine on one picture and reports time and peak graphics memory.
param(
    [Parameter(Mandatory)][string]$Picture,
    [Parameter(Mandatory)][string]$OutName,
    [string]$Quality = 'auto',
    [int]$Seed = 0,
    # The engine's own GLB takes about 30 s and has a shattered UV map; mesh-finish makes ours.
    [switch]$EngineGlb,
    # Also keeps the shape's grid, so run-texture.ps1 can paint the same shape again.
    [switch]$SaveGrid
)
$ErrorActionPreference = 'Stop'

$Root = Split-Path $PSScriptRoot -Parent
$Build = Join-Path $Root 'vendor\trellis-ggml\build'
$Out = Join-Path $Root 'out'
New-Item -ItemType Directory -Force $Out | Out-Null
$env:PATH = "$Build;$Build\bin;$env:PATH"

$env:T2GLB_VERBOSE = '1'   # also report the UV unwrap and texture bake steps
$log = Join-Path $Out "$OutName.log"
Set-Content $log "picture=$Picture quality=$Quality seed=$Seed"

$glb = if ($EngineGlb) { '--out-glb', "$Out\$OutName.glb" } else { @() }
$grid = if ($SaveGrid) { '--save-grid', "$Out\$OutName.t2grid" } else { @() }

$before = [int](nvidia-smi --query-gpu=memory.used --format=csv,noheader,nounits)
$sampler = Start-Job {
    while ($true) { nvidia-smi --query-gpu=memory.used --format=csv,noheader,nounits; Start-Sleep -Milliseconds 500 }
}
$watch = [Diagnostics.Stopwatch]::StartNew()
try {
    & "$Build\examples\t2_generate.exe" --models-dir (Join-Path $Root 'models\trellis') `
        --input $Picture --out-mesh "$Out\$OutName.t2mesh" @glb @grid `
        --quality $Quality --seed $Seed 2>&1 |
        ForEach-Object {
            # Appended line by line so the log can be followed while the engine works.
            $line = '[{0,7:0.0}s] {1}' -f $watch.Elapsed.TotalSeconds, "$_"
            Add-Content $log $line
            $line
        }
    $exit = $LASTEXITCODE
}
finally {
    $watch.Stop()
    $peak = (Receive-Job $sampler | ForEach-Object { [int]$_ } | Measure-Object -Maximum).Maximum
    Remove-Job $sampler -Force
}
Add-Content $log "exit=$exit seconds=$([int]$watch.Elapsed.TotalSeconds) gpu_before_mib=$before gpu_peak_mib=$peak"
"exit=$exit seconds=$([int]$watch.Elapsed.TotalSeconds) gpu_before_mib=$before gpu_peak_mib=$peak"
