# Downloads model files with resume, then checks size and SHA-256.
# Sets: "3d" (TRELLIS.2), "image" (text to image) and "cutout" (background removal).
param(
    [ValidateSet('3d', 'image', 'cutout')][string[]]$Sets = @('3d', 'image', 'cutout'),
    [string]$Destination = (Join-Path $PSScriptRoot '..\models')
)
$ErrorActionPreference = 'Stop'

# Only parts whose licence leaves selling the output free. Fixed revisions, so files cannot change under us.
$Catalogue = @{
    '3d' = @(
        @{ Folder = 'trellis'; Repo = 'LocalAI-io/dinov3-vitl16-pretrain-lvd1689m-GGUF'; Revision = 'main'; Files = @('dino_f16.gguf') }
        @{ Folder = 'trellis'; Repo = 'LocalAI-io/TRELLIS-image-large-GGUF'; Revision = 'main'; Files = @('ss_dec_f16.gguf') }
        @{ Folder = 'trellis'; Repo = 'LocalAI-io/TRELLIS.2-4B-GGUF'; Revision = 'main'; Files = @(
                'ss_flow_f16.gguf', 'slat_flow_f16.gguf', 'slat_flow_1024_f16.gguf',
                'shape_dec_f16.gguf', 'shape_enc_f16.gguf', 'tex_dec_f16.gguf',
                'tex_slat_flow_512_f16.gguf', 'tex_slat_flow_1024_f16.gguf') }
    )
    'image' = @(
        # Apache-2.0, all three.
        @{ Folder = 'image'; Repo = 'leejet/Z-Image-Turbo-GGUF'; Revision = 'c61c0e422dc8b541b7548cf33a4ef8302b0f8085'; Files = @('z_image_turbo-Q8_0.gguf') }
        @{ Folder = 'image'; Repo = 'Qwen/Qwen3-4B-GGUF'; Revision = 'bc640142c66e1fdd12af0bd68f40445458f3869b'; Files = @('Qwen3-4B-Q8_0.gguf') }
        @{ Folder = 'image'; Repo = 'Comfy-Org/z_image_turbo'; Revision = '6fc90a3b1b653e935a0d175e260736de25b84df5'; Files = @('split_files/vae/ae.safetensors') }
    )
    'cutout' = @(
        # MIT
        @{ Folder = 'cutout'; Repo = 'onnx-community/BiRefNet-ONNX'; Revision = '534d3c82d3bb8b2f0867db6dfbc3a525b8e42f67'; Files = @('onnx/model_fp16.onnx'); SaveAs = 'birefnet_fp16.onnx' }
    )
}
$SpareBytes = 2GB   # keep the drive from filling up completely

New-Item -ItemType Directory -Force $Destination | Out-Null

# Ask Hugging Face for the true size and hash of every file before fetching.
$wanted = foreach ($set in $Sets) {
    foreach ($source in $Catalogue[$set]) {
        $tree = Invoke-RestMethod "https://huggingface.co/api/models/$($source.Repo)/tree/$($source.Revision)?recursive=true"
        foreach ($name in $source.Files) {
            $entry = $tree | Where-Object path -eq $name
            if (-not $entry) { throw "$name not found in $($source.Repo)" }
            $local = if ($source.SaveAs) { $source.SaveAs } else { Split-Path $name -Leaf }
            $folder = Join-Path $Destination $source.Folder
            New-Item -ItemType Directory -Force $folder | Out-Null
            [pscustomobject]@{
                Url = "https://huggingface.co/$($source.Repo)/resolve/$($source.Revision)/$name"
                Name = $local; Path = Join-Path $folder $local; Size = [long]$entry.size; Sha = $entry.lfs.oid
            }
        }
    }
}

$missing = 0L
foreach ($f in $wanted) {
    if (Test-Path $f.Path) { continue }
    $have = if (Test-Path "$($f.Path).part") { (Get-Item "$($f.Path).part").Length } else { 0 }
    $missing += $f.Size - $have
}
$drive = (Get-Item $Destination).PSDrive
if ($missing + $SpareBytes -gt $drive.Free) {
    throw "Not enough space on $($drive.Name): need $([math]::Round($missing/1GB,1)) GB, have $([math]::Round($drive.Free/1GB,1)) GB"
}
"To download: $([math]::Round($missing/1GB,1)) GB"

foreach ($f in $wanted) {
    if (Test-Path $f.Path) { "have  $($f.Name)"; continue }
    "fetch $($f.Name)"
    $part = "$($f.Path).part"
    curl.exe -sSL --fail --retry 5 --retry-delay 5 -C - -o $part $f.Url
    if ($LASTEXITCODE -ne 0) { throw "download failed: $($f.Name)" }
    if ((Get-Item $part).Length -ne $f.Size) { throw "wrong size: $($f.Name)" }
    if ((Get-FileHash $part -Algorithm SHA256).Hash -ne $f.Sha) { throw "wrong checksum: $($f.Name)" }
    Move-Item $part $f.Path
    "ok    $($f.Name)"
}
'all model files present and verified'
