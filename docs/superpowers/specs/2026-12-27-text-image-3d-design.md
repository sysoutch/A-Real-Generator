# A Real 3D Model Generator: design

Date: 2026-12-27. Status: draft, waiting for approval. The name is the folder name and can change.

## Intent

A local Windows app, in the spirit of Hunyuan3D inside ComfyUI, but without ComfyUI:

1. Text to image.
2. Image to 3D model with a UV map and textures (PBR).

Rainer wants to be able to sell the models it makes, anywhere. That rules parts in or out (see Licences).

## What "good enough" means (proposed, to confirm)

The models are **game assets to use and sell**. So a model passes when:

- It has a base colour and a metallic/roughness texture on a UV map.
- The UV map is made of readable pieces that can be repainted in Blender. Hand-made quality is not expected.
- The triangle count can be chosen; the default suits a game prop (about 50,000).
- It looks right from all sides. A watertight mesh (for 3D printing) is not required.
- A few minutes per model is acceptable.

Normal maps and further cleanup are not in the first version.

## Goals

- One desktop app. Type a prompt or drop a picture, get a textured GLB.
- Rust app, C++ AI engines. No Python and no ComfyUI, neither at run time nor to set it up.
- Works on the target PC: Windows 11, RTX 3090 (24 GB), 64 GB RAM, CUDA 12.6, Visual Studio 2022 (MSVC 14.44), Rust MSVC toolchain.
- The GLB opens in Blender with a UV map, a base colour texture and a metallic/roughness texture.

## Non-goals (first version)

Rigging, animation, retopology tools, multi-view input, training, macOS, Linux, AMD, an installer for other people.

## Anti-goals (would make it a failure even if it "works")

- Models that only have colours on their points, with no texture.
- A UV map made of thousands of loose single triangles that nobody can edit.
- Any part whose licence restricts selling the output.
- A setup that needs Rainer to install Python environments.

## Approaches considered

| Approach | Trade-off |
|---|---|
| **Rust app + C++ engines** (picked by Rainer) | One small app, no Python. The 3D engine is young and needs Windows work. |
| All C++ | No bridge between languages, but the interface is much more work. |
| Python without ComfyUI | Official models, including Hunyuan3D, but a large and fragile install. Also the fallback if the C++ engine cannot be made to work. |

Pure Rust was rejected: no Rust version of these 3D models was found.

## Parts

```
Tauri 2 app
  web interface (TypeScript + three.js)
  Rust core: job queue, settings, model downloads, gallery
    |-- image worker      stable-diffusion.cpp   (separate process)
    |-- cutout            BiRefNet through ONNX Runtime (Rust `ort` crate)
    |-- 3D worker         TRELLIS.2 in C++/ggml  (separate process)
```

**Engines run as separate programs, not linked into the app.** Reasons: both engines carry their own copy of the ggml library and could clash; closing the process frees all graphics memory; a crash does not take the app down; cancelling is just stopping the process. Cost: model files are reloaded for every job.

Only one GPU job runs at a time.

### Image worker

The official prebuilt Windows CUDA build of [stable-diffusion.cpp](https://github.com/leejet/stable-diffusion.cpp) (release `master-1338-f59e0ce`, `sd-master-f59e0ce-bin-win-cuda12-x64.zip` plus the CUDA runtime zip, about 1 GB together), checksum verified. Default model: **Z-Image-Turbo** (Apache-2.0), in a quantised GGUF form with its Qwen3 text model and VAE.

### Cutout

The 3D model needs the object without its background. **BiRefNet** (MIT, `onnx-community/BiRefNet-ONNX`, fp16, 490 MB). The result goes to the 3D engine as a transparent picture, which the engine trusts. (First planned on plain black, but the engine removes that by colour and could eat into dark objects.) Pictures that already have transparency skip the cutout.

RMBG-2.0, which the 3D engine can use, is **not** used: it is non-commercial.

### 3D worker

[Asher-1/trellis-ggml](https://github.com/Asher-1/trellis-ggml), a fork of [localai-org/trellis2cpp](https://github.com/localai-org/trellis2cpp), at a pinned commit, built from source for CUDA arch 86. It was chosen because, of the variants read, it is the one that writes UVs and PBR textures by default. It has a command-line tool (`t2_generate`) that goes from image to textured GLB in one run.

Risks, stated plainly:

- It documents Linux only. Windows fixes may be needed. [RobertBeckebans/AI_trellis2cpp](https://github.com/RobertBeckebans/AI_trellis2cpp) has MSVC build scripts to borrow from, but asks for CUDA 12.8 and never ran on NVIDIA.
- It has no users to speak of. We keep our own patches in this repo so it cannot move under us.
- Its default unwrap for messy meshes is not chart-based. We turn on the `xatlas` unwrap and judge the result in Blender.
- One step has no CUDA version and runs on the processor, so it is slower than it could be.
- No cancel inside the engine (handled by stopping the process).

CGAL stays switched off (GPL licence).

## The window

```
+--------------------------------------------------------------+
| Create | Gallery | Settings                                  |
+---------------------+----------------------------------------+
| Prompt              |                                        |
| [...............]   |            3D viewer                   |
| [Make image]        |   (textured / plain / wireframe /      |
|                     |    UV layout and texture maps)         |
| or drop a picture   |                                        |
| [image preview]     |                                        |
| [Make 3D model]     |                                        |
| quality: fast/best  |  [Export GLB] [Open folder]            |
+---------------------+----------------------------------------+
| stage, progress bar, time, Cancel                            |
+--------------------------------------------------------------+
```

- The two steps stay separate so a bad picture can be redone before spending time on 3D.
- **Gallery:** every picture and model is saved with its prompt and settings; reopen or delete.
- **Settings:** models folder, output folder, quality, seed, downloads with sizes and licences.
- States to design: first run (nothing downloaded), downloading, working, cancelled, failed, empty gallery.
- Visual work follows the `ui-overhaul` skill.

## Downloads and disk space

| What | About |
|---|---|
| TRELLIS.2 model files (`LocalAI-io` on Hugging Face, not gated) | 16.4 GB |
| Image model, text model, VAE | 11 to 12 GB (estimate for quantised files) |
| Image engine + CUDA runtime | 1 GB |
| Cutout model | 0.5 GB |
| Build tools and build output | several GB (estimate) |

C: has 50 GB free and D: 28 GB, so this fits on C: but not with much to spare. The models folder is a setting. The app shows the size before each download and checks free space first.

## Errors

- Not enough disk space: say how much is missing, before downloading.
- Interrupted download: resume; verify checksum before use.
- Out of graphics memory: say so and offer the lower quality setting.
- Engine crash: show the last lines of its log, keep the input picture.

## Testing

- Rust unit tests for the job queue, settings, download checks and engine command lines, with fake engine programs.
- Real runs on the RTX 3090 with a fixed set of test pictures (simple object, thin parts, character).
- Each GLB is opened in Blender: UVs present, textures present, screenshot.
- The interface is clicked through and screenshotted in every state.

## Build order

1. **Prove the 3D engine.** Build it on Windows with CUDA 12.6, turn one picture into a GLB, check UVs and textures in Blender. Record time and graphics memory.
   **Stop here and report to Rainer** if this cannot be made to work, or the textures or UVs are not good enough. The fallback is the Python approach.
   How far to go in step 1 (designer's call): Windows build fixes and small patches of our own are fine. Writing a new CUDA kernel or a new unwrapper is not part of it. Upgrading CUDA is asked about first. If there is still no textured GLB after about a working day of effort, stop and report.
2. Image engine and cutout from the command line.
3. Rust core: jobs, settings, downloads.
4. Interface and 3D viewer.
5. Full end-to-end test.

## Licences (not legal advice)

| Part | Licence | Selling the output |
|---|---|---|
| TRELLIS.2 | MIT | no limit stated |
| DINOv3 (used by TRELLIS.2) | Meta DINOv3 License | no limit on output; bars military and weapons uses |
| Z-Image-Turbo | Apache-2.0 | no limit stated |
| BiRefNet | MIT | no limit stated |
| stable-diffusion.cpp, trellis-ggml, xatlas | MIT | code |
| Hunyuan3D 2.1 (**not used**) | Tencent community licence | outputs may not be used in the EU, UK or South Korea |
| RMBG-2.0 (**not used**) | CC BY-NC 4.0 | non-commercial |

**Weapon models.** The DINOv3 licence forbids using it for "the development or use of guns or illegal weapons" and for "military or warfare purposes". My reading is that this is about real weapons, not a fictional gun prop for a game, but the licence does not say so either way.

Licences cover the tools. A prompt or picture of someone else's character or brand can still not be sold.

## Left to the builder

Folder layout, crate choices beyond those named, exact quantisation levels, visual design within the sketch above.
