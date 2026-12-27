# Builds the 3D engine's command-line tools with MSVC and CUDA.
$ErrorActionPreference = 'Stop'

$Root = Split-Path $PSScriptRoot -Parent
$Source = Join-Path $Root 'vendor\trellis-ggml'
$Build = Join-Path $Source 'build'   # the engine requires it inside its source tree
$CudaArch = '86'   # RTX 30 series

$vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -property installationPath
Import-Module "$vs\Common7\Tools\Microsoft.VisualStudio.DevShell.dll"
Enter-VsDevShell -VsInstallPath $vs -SkipAutomaticLocation -DevCmdArguments '-arch=x64 -host_arch=x64' | Out-Null

cmake -S $Source -B $Build -G Ninja `
    -DCMAKE_BUILD_TYPE=Release `
    -DGGML_CUDA=ON "-DCMAKE_CUDA_ARCHITECTURES=$CudaArch" `
    -DTRELLIS2_CGAL=OFF -DTRELLIS2_RMBG=OFF -DTRELLIS2_CUMESH=OFF
if ($LASTEXITCODE -ne 0) { throw 'configure failed' }

cmake --build $Build --target t2_generate t2_texture
if ($LASTEXITCODE -ne 0) { throw 'build failed' }
