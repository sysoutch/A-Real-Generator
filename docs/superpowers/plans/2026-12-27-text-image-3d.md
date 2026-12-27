# A Real 3D Model Generator: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:executing-plans. Steps use checkbox syntax.

**Goal:** A Windows app that turns a prompt or a picture into a GLB with UVs and PBR textures.

**Architecture:** Tauri 2 app (Rust core, TypeScript + three.js). Both AI engines run as separate programs. Cutout runs in Rust with ONNX Runtime.

**Tech Stack:** Rust 1.97 (MSVC), Tauri 2, TypeScript, three.js, `ort`, C++ engines built with MSVC 14.44 + CUDA 12.6.

**Spec:** [design](../specs/2026-12-27-text-image-3d-design.md)

## Global Constraints

- No Python and no ComfyUI, at run time or setup.
- No part whose licence restricts selling output: no Hunyuan3D, no RMBG-2.0, CGAL off.
- Pinned: trellis-ggml `e729e0d29efff96de4b1b98230ec6b74a318adb8`; stable-diffusion.cpp `master-1338-f59e0ce`.
- Our engine changes live in `engines/patches/`; `vendor/`, `models/`, `build/` are not committed.
- One GPU job at a time. Models folder is a setting. Check free space before downloading.
- Default output about 50,000 triangles, base colour + metallic/roughness textures.
- Nothing is pushed.

## Review Focus

- A path with spaces or non-ASCII letters (engine uses `fopen`): the app copies inputs to an ASCII working folder.
- A picture with a busy background: cutout runs first; the engine gets a plain background.
- A picture that is huge, tiny, or WebP: the app re-encodes to PNG with a longest side of 1024.
- Cancel during a job: the engine process is gone and graphics memory is free afterwards.
- A half-downloaded model file: never passed to an engine (size and SHA-256 checked).

## Task 1: 3D engine on Windows (the gate)

**Files:** `scripts/setup-engine.ps1`, `scripts/build-engine.ps1`, `scripts/download-models.ps1`, `engines/patches/*.patch`, `tools/check_glb.py` (runs inside Blender only), `docs/engine-results.md`.

- [ ] Clone at the pinned commit with submodules, `core.autocrlf=false`.
- [ ] Download the ten GGUF files with resume; verify size and SHA-256 against the Hugging Face tree API.
- [ ] Configure: Ninja, Release, `GGML_CUDA=ON`, `CMAKE_CUDA_ARCHITECTURES=86`, `TRELLIS2_CGAL=OFF`, `TRELLIS2_RMBG=OFF`, `TRELLIS2_CUMESH=OFF`. Build target `t2_generate`.
- [ ] Fix build errors with minimal patches, saved to `engines/patches/`.
- [ ] Run `t2_generate --models-dir models/trellis --input <test.png> --out-mesh out/a.t2mesh --out-glb out/a.glb`. Record time and peak graphics memory.
- [ ] `check_glb.py` asserts: one mesh, a UV layer, base colour and metallic/roughness images; prints triangle and UV island counts; renders four views and the UV layout.
- [ ] Look at the renders and the texture. Write results to `docs/engine-results.md`. **If it fails or looks poor, stop and report.**
- [ ] Commit.

## Task 2: Image engine and cutout

**Files:** `scripts/setup-image-engine.ps1`, `scripts/make-picture.ps1`, `crates/cutout`, `tools/test_cutout.py`.

**Produces:** program `cutout MODEL.onnx IN OUT.png`; in the library `open`, `fit` (longest side 1024), `is_cut_out`, `apply_mask` and `Cutter`. The result is a transparent picture.

- [x] Fetch the pinned CUDA release and checksum it; fetch Z-Image-Turbo GGUF, Qwen3 GGUF, VAE and BiRefNet ONNX.
- [x] Generate one picture with `sd-cli`; feed it through cutout and Task 1.
- [x] Tests: the mask becomes transparency; an already transparent input skips the model.
- [x] Commit.
## Task 3: Rust core

**Files:** `crates/core/src/{settings,catalogue,engines,process,jobs,work,library,compare,snapshot}.rs`, `crates/core/tests/`.

**Produces:** `Settings`; `catalogue::packs()/state()`; `Runner::{submit, cancel, forget, jobs}` with `Request::{Picture, Model, Download}`; `Library::{list, add_picture, rename, choose, delete, export}`; `compare()`, which picks the closest colour version without Blender.

- [x] Tests first, with a fake engine program: one job at a time, cancel kills the process, bad checksum rejected, low disk space refused, progress lines parsed from the real output recorded in Task 1.
- [x] Implement; commit.

## Task 4: Window

**Files:** `app/src-tauri/`, `app/src/{main,store,api,jobbar}.ts`, `app/src/{views,viewer,ui}/`, `app/tests/`.

- [x] Create, Gallery and Settings views as sketched in the spec; three.js viewer with textured, plain, wireframe, UV and texture-map modes.
- [x] States: first run, downloading, working, cancelled, failed, empty gallery.
- [x] Follow `ui-overhaul`; screenshot every view and state; commit.

## Task 5: End to end

- [x] Prompt to GLB and picture to GLB in the built app (tractor twice, teapot).
- [ ] Open a model of each subject in Blender. Only the first tractor was opened so far.
- [x] README with setup and licences; commit.
