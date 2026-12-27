# Builds t2_export and re-exports one saved mesh with the given settings.
param(
    [Parameter(Mandatory)][string]$Mesh,
    [Parameter(Mandatory)][string]$OutName,
    [hashtable]$Settings = @{}   # engine environment variables, e.g. @{ T2GLB_DECIMATION = 50000 }
)
$ErrorActionPreference = 'Stop'

$Root = Split-Path $PSScriptRoot -Parent
$Source = Join-Path $Root 'vendor\trellis-ggml'
$Build = Join-Path $Source 'build'
$Tool = Join-Path $Root 'build\t2_export.exe'
$Code = Join-Path $Root 'engines\tools\t2_export.cpp'

if (-not (Test-Path $Tool) -or (Get-Item $Code).LastWriteTime -gt (Get-Item $Tool).LastWriteTime) {
    $vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -property installationPath
    Import-Module "$vs\Common7\Tools\Microsoft.VisualStudio.DevShell.dll"
    Enter-VsDevShell -VsInstallPath $vs -SkipAutomaticLocation -DevCmdArguments '-arch=x64 -host_arch=x64' *> $null
    New-Item -ItemType Directory -Force (Split-Path $Tool) | Out-Null
    cl /nologo /O2 /EHsc /MD /DTRELLIS2_SHARED "/I$Source" "/Fo$Root\build\t2_export.obj" "/Fe$Tool" $Code "$Build\trellis2.lib"
    if ($LASTEXITCODE -ne 0) { throw 'compile failed' }
}

$env:PATH = "$Build;$Build\bin;$env:PATH"
$env:T2GLB_VERBOSE = '1'
foreach ($key in $Settings.Keys) { Set-Item "env:$key" $Settings[$key] }
$watch = [Diagnostics.Stopwatch]::StartNew()
try {
    & $Tool $Mesh (Join-Path $Root "out\$OutName.glb") 2>&1 |
        ForEach-Object { "$_" } | Where-Object { $_ -notmatch 'global round|refine phase' }
    "exit=$LASTEXITCODE seconds=$([int]$watch.Elapsed.TotalSeconds)"
}
finally {
    foreach ($key in $Settings.Keys) { Remove-Item "env:$key" }
}
