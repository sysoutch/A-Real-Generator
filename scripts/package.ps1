# Packs the built app and engine into one archive under release\, ready to download and start.
# Needs build-app.ps1 and collect-engine.ps1 first.
$ErrorActionPreference = 'Stop'

$Root = Split-Path $PSScriptRoot
$Release = Join-Path $Root 'release'
$Built = Join-Path $Root 'target/release'
$LargestAsset = 2GB   # what GitHub accepts for one file
$version = (Get-Content "$Root/app/src-tauri/tauri.conf.json" -Raw | ConvertFrom-Json).version
$platform = if ($IsWindows) { 'windows-x64' } else { 'linux-x64' }
$name = "A-Real-Generator-$version-$platform"
$folder = Join-Path $Release $name

if (-not (Test-Path "$Release/engine-3d")) { throw 'run build-engine.ps1 and collect-engine.ps1 first' }
if (Test-Path $folder) { Remove-Item -Recurse -Force $folder }
New-Item -ItemType Directory "$folder/licences" | Out-Null

$ending = if ($IsWindows) { '.exe' } else { '' }
foreach ($program in 'a-real-generator', 'cutout', 'mesh-finish') { Copy-Item "$Built/$program$ending" $folder }
if ($IsWindows) {
    Copy-Item "$Built/DirectML.dll" $folder
    & "$PSScriptRoot/copy-runtime.ps1" $folder
    Copy-Item "$Release/engine-3d" $folder -Recurse
} else {
    cp -a "$Release/engine-3d" $folder
    if ($LASTEXITCODE) { throw 'copying the engine failed' }
}
# Most of the size, and the same files that the app downloads for making pictures anyway (catalogue.rs).
$downloadedLater = Get-ChildItem "$folder/engine-3d" -File | Where-Object Name -Match '^(lib)?cublas'
if (-not $downloadedLater) { throw 'the libraries that the app downloads itself were expected in engine-3d' }
$downloadedLater | Remove-Item
Copy-Item "$Root/docs/release-readme.txt" "$folder/README.txt"
Copy-Item "$Root/LICENSE" "$folder/LICENSE.txt"
Copy-Item "$Root/licences/*" "$folder/licences"
& "$PSScriptRoot/collect-licences.ps1" "$folder/licences"

$archive = "$folder$(if ($IsWindows) { '.zip' } else { '.tar.gz' })"
if (Test-Path $archive) { Remove-Item $archive }
if ($IsWindows) { & "$env:SystemRoot\System32\tar.exe" -a -cf $archive -C $Release $name }
else { tar -czf $archive -C $Release $name }
if ($LASTEXITCODE) { throw 'packing failed' }
$size = (Get-Item $archive).Length
if ($size -ge $LargestAsset) { throw "$archive is too big for a GitHub release" }
"Packed $archive, $([math]::Round($size / 1MB)) MB"
