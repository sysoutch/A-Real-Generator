# Builds the app into target\release.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Push-Location "$root\app"
try {
    npm ci
    if ($LASTEXITCODE) { throw 'the page packages could not be installed' }
    npm run build
    if ($LASTEXITCODE) { throw 'the page could not be built' }
} finally { Pop-Location }
Push-Location $root
try {
    cargo build --release -p cutout -p finish
    if ($LASTEXITCODE) { throw 'the helper programs could not be built' }
    cargo build --release -p a-real-3d-model-generator --features custom-protocol
    if ($LASTEXITCODE) { throw 'the app could not be built' }
} finally { Pop-Location }
"Done: $root\target\release\a-real-3d-model-generator.exe"
