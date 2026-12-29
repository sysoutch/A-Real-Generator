# Puts the built 3D engine and every library it needs into release\engine-3d, so it runs without
# CUDA or Visual Studio installed.
$ErrorActionPreference = 'Stop'

$Root = Split-Path $PSScriptRoot
$Source = Join-Path $Root 'vendor/trellis-ggml'
$Build = Join-Path $Source 'build'
$OwnCuda = Join-Path $Root 'build/cuda'
$Cuda = if (Test-Path $OwnCuda) { $OwnCuda } else { $env:CUDA_PATH }
$Target = Join-Path $Root 'release/engine-3d'
$CudaLibraries = 'cudart', 'cublas', 'cublasLt'

if (Test-Path $Target) { Remove-Item -Recurse -Force $Target }
New-Item -ItemType Directory $Target | Out-Null
if ($IsWindows) {
    Copy-Item "$Build\examples\t2_generate.exe", "$Build\examples\t2_texture.exe", "$Build\trellis2.dll", "$Build\bin\ggml*.dll" $Target
    foreach ($name in $CudaLibraries) { Copy-Item "$Cuda\bin\${name}64_12.dll" $Target }
    & "$PSScriptRoot\copy-runtime.ps1" $Target
} else {
    # -a keeps the links between the names of a library, instead of storing it several times.
    bash -c 'set -e; cp -a "$1"/examples/t2_generate "$1"/examples/t2_texture "$3"
        find "$1" -maxdepth 2 -name "*.so*" -not -path "*/_deps/*" -exec cp -a {} "$3" \;
        for name in cudart cublas cublasLt; do cp -a "$2"/lib*/lib$name.so.12* "$3"; done' collect $Build $Cuda $Target
    if ($LASTEXITCODE) { throw 'copying the engine failed' }
}
$licences = New-Item -ItemType Directory "$Target/licences"
Copy-Item "$Source/LICENSE" "$licences/trellis-ggml.txt"
Copy-Item "$Source/third_party/ggml/LICENSE" "$licences/ggml.txt"
$eula = "$Cuda/LICENSE", "$Cuda/EULA.txt" | Where-Object { Test-Path $_ } | Select-Object -First 1
Copy-Item $eula "$licences/nvidia-cuda.txt"
"The engine is in $Target"
