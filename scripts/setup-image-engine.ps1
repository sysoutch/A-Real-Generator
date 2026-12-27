# Fetches the ready-made Windows build of stable-diffusion.cpp (MIT) and checks it.
$ErrorActionPreference = 'Stop'

$Engine = Join-Path (Split-Path $PSScriptRoot -Parent) 'vendor\sd-cpp'
$Release = 'https://github.com/leejet/stable-diffusion.cpp/releases/download/master-1338-f59e0ce'
$Archives = [ordered]@{
    'sd-master-f59e0ce-bin-win-cuda12-x64.zip' = '31c878266680861fa26f1986e825eca6032633818f90a70a73f12608dad9e570'
    'cudart-sd-bin-win-cu12-x64.zip'           = 'fe20366827d357c00797eebb58244dddab7fd9a348d70090c3871004c320f38d'
}

if (Test-Path "$Engine\sd-cli.exe") { 'image engine already present'; return }
$fresh = "$Engine.new"
if (Test-Path $fresh) { Remove-Item -Recurse -Force $fresh }   # left over from a broken run of this script
New-Item -ItemType Directory $fresh | Out-Null
foreach ($name in $Archives.Keys) {
    $zip = Join-Path $fresh $name
    curl.exe -sSL --fail --retry 5 --retry-delay 5 -o $zip "$Release/$name"
    if ($LASTEXITCODE -ne 0) { throw "download failed: $name" }
    if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $Archives[$name]) { throw "wrong checksum: $name" }
    Expand-Archive $zip $fresh
    Remove-Item $zip
    "ok    $name"
}
Move-Item $fresh $Engine
if (-not (Test-Path "$Engine\sd-cli.exe")) { throw "sd-cli.exe is not where it was expected in $Engine" }
'image engine ready'
