# Downloads the TRELLIS.2 model files (GGUF) with resume, then checks size and SHA-256.
param(
    [string]$Destination = (Join-Path $PSScriptRoot '..\models\trellis')
)
$ErrorActionPreference = 'Stop'

$Org = 'LocalAI-io'
$Files = @{
    'dinov3-vitl16-pretrain-lvd1689m-GGUF' = @('dino_f16.gguf')
    'TRELLIS-image-large-GGUF'             = @('ss_dec_f16.gguf')
    'TRELLIS.2-4B-GGUF'                    = @(
        'ss_flow_f16.gguf', 'slat_flow_f16.gguf', 'slat_flow_1024_f16.gguf',
        'shape_dec_f16.gguf', 'shape_enc_f16.gguf', 'tex_dec_f16.gguf',
        'tex_slat_flow_512_f16.gguf', 'tex_slat_flow_1024_f16.gguf')
}
$SpareBytes = 2GB   # keep the drive from filling up completely

New-Item -ItemType Directory -Force $Destination | Out-Null

# Ask Hugging Face for the true size and hash of every file before fetching.
$wanted = foreach ($repo in $Files.Keys) {
    $tree = Invoke-RestMethod "https://huggingface.co/api/models/$Org/$repo/tree/main"
    foreach ($name in $Files[$repo]) {
        $entry = $tree | Where-Object path -eq $name
        if (-not $entry) { throw "$name not found in $repo" }
        [pscustomobject]@{ Repo = $repo; Name = $name; Size = [long]$entry.size; Sha = $entry.lfs.oid }
    }
}

$missing = 0L
foreach ($f in $wanted) {
    $path = Join-Path $Destination $f.Name
    if (Test-Path $path) { continue }
    $have = if (Test-Path "$path.part") { (Get-Item "$path.part").Length } else { 0 }
    $missing += $f.Size - $have
}
$drive = (Get-Item $Destination).PSDrive
if ($missing + $SpareBytes -gt $drive.Free) {
    throw "Not enough space on $($drive.Name): need $([math]::Round($missing/1GB,1)) GB, have $([math]::Round($drive.Free/1GB,1)) GB"
}
"To download: $([math]::Round($missing/1GB,1)) GB"

foreach ($f in $wanted) {
    $path = Join-Path $Destination $f.Name
    if (Test-Path $path) { "have  $($f.Name)"; continue }
    "fetch $($f.Name)"
    $url = "https://huggingface.co/$Org/$($f.Repo)/resolve/main/$($f.Name)"
    curl.exe -sSL --fail --retry 5 --retry-delay 5 -C - -o "$path.part" $url
    if ($LASTEXITCODE -ne 0) { throw "download failed: $($f.Name)" }
    if ((Get-Item "$path.part").Length -ne $f.Size) { throw "wrong size: $($f.Name)" }
    $sha = (Get-FileHash "$path.part" -Algorithm SHA256).Hash
    if ($sha -ne $f.Sha) { throw "wrong checksum: $($f.Name)" }
    Move-Item "$path.part" $path
    "ok    $($f.Name)"
}
'all model files present and verified'
