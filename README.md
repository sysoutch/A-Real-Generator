# A Real 3D Model Generator

A Windows app that turns a sentence or a picture into a 3D model with a UV map and textures (GLB).
Everything runs on your own computer. No ComfyUI, no Python, no account.

- Describe something and get a picture, or bring your own (choose, drop or paste it), also HEIC photos from iPhones.
- Turn the picture into a model. The app paints it several times and keeps the version closest to the
  picture; you can pick another.
- Look at it from all sides, with and without colours, as a wireframe, or at its UV map and textures.
- Save it as a GLB for Blender or a game engine.

## What you need

- Windows 11 and an NVIDIA graphics card. Built and tested only on an RTX 3090 (24 GB); models peak at
  about 13 GB of graphics memory in Fast quality.
- About 30 GB of disk space for the AI files, plus room for the build.
- To build: Visual Studio 2022 with C++, CUDA 12.6, CMake, Rust (MSVC) and Node.js 22.

Other NVIDIA generations need a different `$CudaArch` in `scripts\build-engine.ps1`.

## Set up

Run these in PowerShell 7, in the project folder, one after another:

```powershell
scripts\setup-engine.ps1
scripts\build-engine.ps1
scripts\build-app.ps1
```

Then start `target\release\a-real-3d-model-generator.exe`. On the first start it offers to download the
AI files. You can stop the download at any time; it continues where it left off.

Pictures and models are kept in `library\`, settings in `settings.json`. Both folders can be changed
under Settings.

## Selling what you make

Parts whose licence limits selling the results were left out. Used are TRELLIS.2 (MIT), DINOv3 (its own
licence, which bars real weapons and military use), Z-Image-Turbo and Qwen3 (Apache 2.0), BiRefNet,
stable-diffusion.cpp and trellis-ggml (MIT). This is not legal advice. Characters and brands that belong
to someone else stay theirs, whatever tool makes the model.

## How it is put together

| Folder | What it does |
|---|---|
| `app/` | The window: TypeScript and three.js in Tauri 2 |
| `crates/core` | Settings, downloads, the job queue, the gallery, picking the closest colours |
| `crates/cutout` | Cuts the object out of a picture |
| `crates/finish` | Rebuilds the engine's raw mesh: clean surface, UV map, textures |
| `scripts/` | Setup, and every step from the command line |
| `engines/patches` | Our changes to the 3D engine |
| `docs/` | The design, and what was measured |

The AI engines are separate programs that run one at a time, so a crash or a cancel never takes the app down.

## Tests

```powershell
cargo test
```

`app\tests` drives the built app itself. Build it with
`cargo build --profile quick -p a-real-3d-model-generator --features custom-protocol`, copy `cutout.exe`,
`mesh-finish.exe` and the DLLs beside them from `target\release` to `target\quick`, then run
`node app\tests\clicks.mjs <empty folder>` (uses it like a person), `tour.mjs` (screenshots of every page)
`pictures.mjs` (every way to add a picture), `stop.mjs` (stopping the real engines), `download.mjs` (0.5 GB),
`full.mjs` (the real engines, about 8 minutes) or `models.mjs` (a model from each picture you name).
Most of them need sample models in `out\`, which are not part of the repository.

## Known limits

Glass does not become see-through, and the side the picture does not show is made up. More in
[docs/engine-results.md](docs/engine-results.md).
