# Finishes several painted versions of one shape, scores their colour tones against the
# picture, and keeps the closest as out\<Name>.glb. Also lines them all up in
# out\<Name>_versions.png: the picture first, then the versions in the order given.
param(
    [Parameter(Mandatory)][string]$Picture,
    [Parameter(Mandatory)][string]$Name,
    [Parameter(Mandatory)][string[]]$Meshes
)
$ErrorActionPreference = 'Stop'

$Root = Split-Path $PSScriptRoot -Parent
$Out = Join-Path $Root 'out'
$Blender = 'C:\Program Files\Blender Foundation\Blender 5.1\blender.exe'
$FinishAtOnce = 3      # each one already uses several processor cores
$Tile = 400            # pixels per version in the overview
$Picture = (Resolve-Path $Picture).Path   # Blender needs the full path

$failed = $Meshes | ForEach-Object -ThrottleLimit $FinishAtOnce -Parallel {
    & "$using:Root\target\release\mesh-finish.exe" "$using:Out\$_.t2mesh" "$using:Out\$_.glb" | Out-Null
    if ($LASTEXITCODE -ne 0) { $_ }
}
if ($failed) { throw "finishing failed: $failed" }

$views = Join-Path $Out "${Name}_views"
New-Item -ItemType Directory -Force $views | Out-Null
$glbs = $Meshes | ForEach-Object { "$Out\$_.glb" }
$lines = & $Blender -b --factory-startup --python-exit-code 1 -P "$Root\tools\compare_colours.py" -- `
    $Picture "$views\v" @glbs 2>&1 | ForEach-Object { "$_" }
if ($LASTEXITCODE -ne 0) { throw "comparing failed: $($lines | Select-Object -Last 8 | Out-String)" }

$invariant = [Globalization.CultureInfo]::InvariantCulture
$scores = foreach ($line in $lines) {
    if ($line -match 'COLOUR (\d+) lit tone off by ([\d.]+)') {
        [pscustomobject]@{ Mesh = $Meshes[[int]$Matches[1]]; ToneOffBy = [double]::Parse($Matches[2], $invariant) }
    }
}
if (@($scores).Count -ne $Meshes.Count) { throw "expected $($Meshes.Count) scores, got $(@($scores).Count)" }

$count = $Meshes.Count + 1
$columns = [int][math]::Ceiling($count / 2)
$last = $count - 1
$inputs = @('-i', "$views\v_picture.png") + (0..($last - 1) | ForEach-Object { '-i', "$views\v_${_}_lit.png" })
$scaled = (0..$last | ForEach-Object { "[$_]format=rgba,scale=${Tile}:${Tile}[v$_]" }) -join ';'
$labels = (0..$last | ForEach-Object { "[v$_]" }) -join ''
$layout = (0..$last | ForEach-Object { "$(($_ % $columns) * $Tile)_$([math]::Floor($_ / $columns) * $Tile)" }) -join '|'
$filter = "$scaled;${labels}xstack=inputs=${count}:layout=${layout}:fill=gray[s];" +
    "color=gray:s=$($columns * $Tile)x$(2 * $Tile)[g];[g][s]overlay=shortest=1"
ffmpeg -loglevel error -y @inputs -filter_complex $filter -frames:v 1 "$Out\${Name}_versions.png"
if ($LASTEXITCODE -ne 0) { throw 'making the overview failed' }

$best = $scores | Sort-Object ToneOffBy | Select-Object -First 1
Copy-Item "$Out\$($best.Mesh).glb" "$Out\$Name.glb" -Force
$scores | ForEach-Object { "$($_.Mesh) tones off by $($_.ToneOffBy.ToString($invariant))" }
"kept $($best.Mesh) as $Name.glb"
