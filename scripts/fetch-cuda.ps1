# Fetches only the parts of NVIDIA's CUDA toolkit that building the 3D engine needs, into build\cuda.
# For machines without the toolkit, such as the release build. Works on Windows and Linux.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'   # drawing progress makes unpacking many times slower

$Version = '12.8.1'   # the first with full support for RTX 50 cards
$Source = 'https://developer.download.nvidia.com/compute/cuda/redist'
$Parts = 'cuda_nvcc', 'cuda_cudart', 'cuda_cccl', 'libcublas', 'cuda_nvrtc', 'cuda_profiler_api'

$Target = Join-Path (Split-Path $PSScriptRoot) 'build/cuda'
$platform = if ($IsWindows) { 'windows-x86_64' } else { 'linux-x86_64' }
if (Test-Path $Target) { 'CUDA is already there'; return }
$fresh = "$Target.new"
if (Test-Path $fresh) { Remove-Item -Recurse -Force $fresh }   # left over from a broken run of this script
New-Item -ItemType Directory $fresh | Out-Null

$list = Invoke-RestMethod "$Source/redistrib_$Version.json"
foreach ($part in $Parts) {
    $file = $list.$part.$platform
    $archive = Join-Path $fresh (Split-Path $file.relative_path -Leaf)
    curl -sSL --fail --retry 5 --retry-delay 5 -o $archive "$Source/$($file.relative_path)"
    if ($LASTEXITCODE) { throw "download failed: $part" }
    if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne $file.sha256) { throw "wrong checksum: $part" }
    # Each archive holds one folder; together they make up the toolkit.
    if ($IsWindows) {
        $unpacked = "$fresh/part"
        Expand-Archive $archive $unpacked
        Copy-Item "$unpacked/*/*" $fresh -Recurse -Force
        Remove-Item -Recurse -Force $unpacked
    } else {
        tar -xf $archive -C $fresh --strip-components=1
        if ($LASTEXITCODE) { throw "unpacking failed: $part" }
    }
    Remove-Item $archive
    "ok    $part"
}
# The compiler looks in lib64, as in an installed toolkit, but the parts come with lib.
if ($IsLinux) { ln -s lib "$fresh/lib64" }
Move-Item $fresh $Target
"CUDA $Version is in $Target"
