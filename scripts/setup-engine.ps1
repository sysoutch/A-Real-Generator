# Fetches the 3D engine at its pinned commit and applies our patches.
$ErrorActionPreference = 'Stop'

$Root = Split-Path $PSScriptRoot -Parent
$Engine = Join-Path $Root 'vendor/trellis-ggml'
$Commit = 'e729e0d29efff96de4b1b98230ec6b74a318adb8'
$Url = 'https://github.com/Asher-1/trellis-ggml'

if (-not (Test-Path $Engine)) {
    git clone -c core.autocrlf=false $Url $Engine
}
# The engine's own patches only apply to files with Unix line endings.
git -C $Engine config core.autocrlf false
git -C $Engine checkout --force $Commit
git -C $Engine -c core.autocrlf=false submodule update --init --recursive
if ($LASTEXITCODE -ne 0) { throw 'fetching the engine failed' }
foreach ($dir in @($Engine, "$Engine/third_party/ggml", "$Engine/third_party/RMBG-2.0-GGML")) {
    git -C $dir config core.autocrlf false
    git -C $dir rm -r --cached -q .
    git -C $dir reset --hard -q
    if ($LASTEXITCODE -ne 0) { throw "cannot prepare $dir" }
}

Get-ChildItem (Join-Path $Root 'engines/patches/*.patch') -ErrorAction SilentlyContinue |
    Sort-Object Name | ForEach-Object {
        git -C $Engine apply $_.FullName
        if ($LASTEXITCODE -ne 0) { throw "patch failed: $($_.Name)" }
        "applied $($_.Name)"
    }
