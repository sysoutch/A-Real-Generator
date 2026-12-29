# Builds the 3D engine's command-line tools with CUDA, using MSVC on Windows and GCC on Linux.
param(
    # Graphics card generations: 75 = RTX 20, 86 = RTX 30, 89 = RTX 40, 120a = RTX 50 (needs CUDA 12.8).
    [string]$CudaArch = '86',
    # For other computers than this one: leaves out what only this processor can do.
    [switch]$Portable
)
$ErrorActionPreference = 'Stop'

$Root = Split-Path $PSScriptRoot -Parent
$Source = Join-Path $Root 'vendor/trellis-ggml'
$Build = Join-Path $Source 'build'   # the engine requires it inside its source tree
$OwnCuda = Join-Path $Root 'build/cuda'   # from fetch-cuda.ps1; without it, the installed toolkit is used

if ($IsWindows) {
    $vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -property installationPath
    Import-Module "$vs\Common7\Tools\Microsoft.VisualStudio.DevShell.dll"
    Enter-VsDevShell -VsInstallPath $vs -SkipAutomaticLocation -DevCmdArguments '-arch=x64 -host_arch=x64' | Out-Null
}
$options = @()
if (Test-Path $OwnCuda) {
    $env:CUDA_PATH = $OwnCuda
    $env:PATH = (Join-Path $OwnCuda 'bin') + [IO.Path]::PathSeparator + $env:PATH
    $options += "-DCUDAToolkit_ROOT=$OwnCuda"
    # An installed toolkit is known to the system; this one the linker has to be shown.
    if ($IsLinux) { $options += "-DCMAKE_EXE_LINKER_FLAGS=-Wl,-rpath-link,$OwnCuda/lib" }
}
if ($Portable) { $options += '-DGGML_NATIVE=OFF' }

cmake -S $Source -B $Build -G Ninja `
    -DCMAKE_BUILD_TYPE=Release `
    -DGGML_CUDA=ON "-DCMAKE_CUDA_ARCHITECTURES=$CudaArch" `
    -DTRELLIS2_CGAL=OFF -DTRELLIS2_RMBG=OFF -DTRELLIS2_CUMESH=OFF @options
if ($LASTEXITCODE -ne 0) { throw 'configure failed' }

cmake --build $Build --target t2_generate t2_texture
if ($LASTEXITCODE -ne 0) { throw 'build failed' }
