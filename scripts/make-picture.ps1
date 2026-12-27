# Makes a picture from a sentence, composed so that it turns into a good 3D model.
param(
    [Parameter(Mandatory)][string]$Prompt,
    # Plain letters only: the engines cannot open other file names.
    [Parameter(Mandatory)][ValidatePattern('^[A-Za-z0-9_-]+$')][string]$Name,
    [int]$Seed = 0,
    # Uses the prompt exactly as written, without the words that keep the object whole and alone.
    [switch]$ExactPrompt
)
$ErrorActionPreference = 'Stop'

$Root = Split-Path $PSScriptRoot -Parent
$Engine = Join-Path $Root 'vendor\sd-cpp'
$Models = Join-Path $Root 'models\image'
$Out = Join-Path $Root 'out'
$ForModels = 'A single object, fully in view and centered, seen slightly from above at a three-quarter angle. ' +
    'Plain light grey studio background, soft even lighting, no strong shadows, sharp focus, no text.'
$Side = 1024     # what the 3D engine looks at
$Steps = 8       # the Turbo model is made for few steps
$Guidance = 1.0  # and for no extra guidance

if (-not $Prompt.Trim()) { throw 'the prompt is empty' }
$text = if ($ExactPrompt) { $Prompt } else { "$($Prompt.Trim().TrimEnd('.')). $ForModels" }
New-Item -ItemType Directory -Force $Out | Out-Null
$log = Join-Path $Out "${Name}_picture.log"
$picture = Join-Path $Out "${Name}_picture.png"
if (Test-Path $picture) { Remove-Item $picture }   # so an old picture cannot pass for a new one

$watch = [Diagnostics.Stopwatch]::StartNew()
& "$Engine\sd-cli.exe" --diffusion-model "$Models\z_image_turbo-Q8_0.gguf" --llm "$Models\Qwen3-4B-Q8_0.gguf" `
    --vae "$Models\ae.safetensors" --prompt $text --width $Side --height $Side --steps $Steps `
    --cfg-scale $Guidance --seed $Seed --disable-image-metadata --output $picture *> $log
if ($LASTEXITCODE -ne 0 -or -not (Test-Path $picture)) { throw "making the picture failed, see $log" }
"picture $picture $([int]$watch.Elapsed.TotalSeconds)s"
