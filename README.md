# A Real Generator

Turns a sentence or a picture into a 3D model with a UV map and textures (GLB), on your own computer.
For Windows and Linux. No ComfyUI, no Python, no account.

[**Download the latest version**](https://github.com/sysoutch/A-Real-Generator/releases/latest)

![The app with a finished model of a small green dragon and its four colour versions](docs/images/create.png)

- Describe something and get a picture, or bring your own: choose it, drop it or paste it.
- Turn the picture into a model. The app paints it several times and keeps the version closest to the
  picture; you can pick another.
- Look at it from all sides, with and without colours, as a wireframe, or at its UV map and textures.
- Save it as a GLB for Blender or a game engine.

| | |
|---|---|
| ![A red toy tractor made from one sentence](docs/images/tractor.png) | ![The dragon as a wireframe](docs/images/wireframe.png) |
| ![The dragon's UV map](docs/images/uv-map.png) | ![The gallery with models and pictures](docs/images/gallery.png) |

These models were made by the app from one sentence each, at Fast quality, and not touched up.

## What you need

- An NVIDIA graphics card, RTX 20 or newer, with about 14 GB of free graphics memory. Models peaked at
  about 13 GB at Fast quality. Fine quality can need almost 24 GB.
- About 35 GB of free disk space. The app downloads 29 GB of AI files on the first start; you can stop at any
  time and it continues where it left off.
- Windows 11, or Linux with glibc 2.39 or newer, such as Ubuntu 24.04.

Everything was tested on one computer with an RTX 3090 (24 GB). Other cards are built for but not tested.
A model at Fast quality took 2 to 6 minutes there, depending on the object and the number of colour versions.

## Install

**Windows:** unpack the zip into a folder of your choice and start `a-real-generator.exe`. The app is not
signed, so Windows may warn you: choose "More info", then "Run anyway".

**Linux:** unpack the archive, install what the window needs, and start the app:

```bash
sudo apt install libwebkit2gtk-4.1-0 libgomp1 curl
./a-real-generator
```

Choose a folder with plain letters only in its path (no ä, é or similar). Pictures, models and settings
are kept inside it. To update, unpack the new version over the old one.

HEIC photos from iPhones and AVIF pictures open on Windows only. If Windows lacks what it needs for them, the
app names the extensions to get from the Microsoft Store.

## Selling what you make

Parts whose licence limits selling the results were left out. Used are TRELLIS.2 (MIT), DINOv3 (its own
licence, which bars real weapons and military use), Z-Image-Turbo and Qwen3 (Apache 2.0), BiRefNet,
stable-diffusion.cpp and trellis-ggml (MIT), and NVIDIA's CUDA libraries (their own licence). This is not legal advice. Characters and brands that belong
to someone else stay theirs, whatever tool makes the model.

## Licence

The code of this project is under the [MIT licence](LICENSE). The AI files and engines it uses have their own,
listed above and in the `licences` folders of a release.

## Known limits

Glass does not become see-through, and the side the picture does not show is made up. More in
[docs/engine-results.md](docs/engine-results.md).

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

## Build it yourself

You need PowerShell 7, CMake, Ninja, Rust and Node.js 22, plus Visual Studio 2022 with C++ on Windows or
GCC and `libwebkit2gtk-4.1-dev` on Linux. Run these in the project folder, one after another:

```powershell
scripts/fetch-cuda.ps1      # 1 to 2 GB; leave it out if CUDA 12 is installed
scripts/setup-engine.ps1
scripts/build-engine.ps1    # for RTX 30; -CudaArch 89 for RTX 40, 120a for RTX 50
scripts/build-app.ps1
```

Then start `target/release/a-real-generator`. `scripts/collect-engine.ps1` and `scripts/package.ps1` make
the archive for a release. Pushing a tag such as `v0.1.1` builds both systems on GitHub and publishes them.

### Tests

```powershell
cargo test
```

`app/tests` drives the built app itself, on Windows. Build it with
`cargo build --profile quick -p a-real-generator --features custom-protocol`, copy `cutout.exe`,
`mesh-finish.exe` and the DLLs beside them from `target\release` to `target\quick`, then run
`node app\tests\clicks.mjs <empty folder>` (uses it like a person), `tour.mjs` (screenshots of every page),
`pictures.mjs` (every way to add a picture), `stop.mjs` (stopping the real engines), `download.mjs` (0.5 GB),
`first-start.mjs` (an unpacked release, 1.1 GB), `full.mjs` (the real engines, about 8 minutes) or `models.mjs` (a model from each picture you name).
Most of them need sample models in `out\`, which are not part of the repository.
`smoke-linux.sh` opens the packed Linux app and is part of the release build.
