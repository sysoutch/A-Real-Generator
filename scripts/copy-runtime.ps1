# Copies the Visual C++ libraries beside a program, as Microsoft allows, so nobody has to install them.
param([Parameter(Mandatory)][string]$Target)
$ErrorActionPreference = 'Stop'

$vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -property installationPath
$redist = Get-ChildItem "$vs\VC\Redist\MSVC" -Directory | Where-Object Name -match '^\d+\.\d+\.\d+$' |
    Sort-Object { [version]$_.Name } | Select-Object -Last 1 | ForEach-Object { "$_\x64" }
if (-not $redist) { throw 'the Visual C++ libraries were not found' }
Copy-Item "$redist\Microsoft.VC*.CRT\msvcp140.dll", "$redist\Microsoft.VC*.CRT\msvcp140_1.dll",
    "$redist\Microsoft.VC*.CRT\vcruntime140.dll", "$redist\Microsoft.VC*.CRT\vcruntime140_1.dll",
    "$redist\Microsoft.VC*.OpenMP\vcomp140.dll" $Target
