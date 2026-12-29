# Gathers the licence texts of every Rust and JavaScript package the app is made of.
param([Parameter(Mandatory)][string]$Target)
$ErrorActionPreference = 'Stop'

$Root = Split-Path $PSScriptRoot
$platform = if ($IsWindows) { 'x86_64-pc-windows-msvc' } else { 'x86_64-unknown-linux-gnu' }

function Get-LicenceText([string]$Name, [string]$Version, [string]$Kind, [string]$Folder) {
    "=" * 80
    "$Name $Version ($Kind)"
    "=" * 80
    Get-ChildItem $Folder -File | Where-Object Name -match '^(licen[cs]e|copying|notice|ofl)' | Sort-Object Name |
        ForEach-Object { Get-Content $_ -Raw }
    ''
}

$metadata = cargo metadata --format-version 1 --locked --filter-platform $platform --manifest-path "$Root/Cargo.toml" | ConvertFrom-Json -AsHashtable
if ($LASTEXITCODE) { throw 'the package list could not be read' }
$used = $metadata.resolve.nodes.id
$metadata.packages | Where-Object { $_.source -and $_.id -in $used } | Sort-Object { $_.name } |
    ForEach-Object { Get-LicenceText $_.name $_.version $_.license (Split-Path $_.manifest_path) } |
    Set-Content "$Target/rust-packages.txt"

$page = Get-Content "$Root/app/package.json" -Raw | ConvertFrom-Json
$page.dependencies.PSObject.Properties.Name | ForEach-Object {
    $folder = "$Root/app/node_modules/$_"
    $package = Get-Content "$folder/package.json" -Raw | ConvertFrom-Json
    Get-LicenceText $package.name $package.version $package.license $folder
} | Set-Content "$Target/page-packages.txt"
