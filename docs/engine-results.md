# 3D engine on Windows: results so far

RTX 3090, CUDA 12.6, MSVC 14.44. Test picture: the engine's sample typewriter.

## Works

- Builds with one small patch (`engines/patches/0001-windows-msvc.patch`).
- Picture to GLB with base colour and metallic/roughness textures. Shape is very good.

## Speed (512 setting)

| Model | Before | Now |
|---|---|---|
| Typewriter | 234 s | 122 s |
| Chair | 136 s | 59 s |
| Character | 140 s | 59 s |

Picture to raw mesh, one run each, loading included. The rebuild step adds 12 to 20 s.
The typewriter's 122 s includes 19 s before the first stage; other runs needed 6 to 10 s.
Peak graphics memory 11.8 to 14.1 GB.

Two changes:

- `engines/patches/0002-fast-rope-concat.patch`. Timing each operation showed 1.35 s of every 2.1 s
  pass going into CONCAT: ggml-cuda started one kernel per token, about 245,000 per pass. The same
  numbers are now joined in one go. The meshes of all three models are byte-identical to before.
- The engine's own GLB is no longer made (about 30 s). `run-engine.ps1 -EngineGlb` still does it.

Tried and left off: `TRELLIS2_SDPA_FLASH=1` saved about 15 s on the chair before the fix but changes
the shape; `NVIDIA_TF32_OVERRIDE=1` made no difference to speed or output.

The default ("auto") setting was stopped unfinished after 17 minutes and has not been retried since.

## UV map: fails as shipped

| Input to the engine's UV step | Triangles | UV pieces |
|---|---|---|
| Raw engine mesh (default) | 469,144 | 100,110 |
| Raw engine mesh, 50,000 target | 41,704 | about 17,400 |
| Surface rebuilt first (voxel 1/256, Blender test) | 49,868 | about 8,000 |
| Rebuilt and smoothed (Blender test) | 49,884 | 4,735 |

The raw mesh has tens of thousands of edges shared by three or more triangles.
The last two rows used a placeholder colour.

## Rebuild step in Rust (`crates/finish`, program `mesh-finish`)

Rebuilds the outer surface as one shell, simplifies, unwraps, and copies the colours over.
Default settings: 50,000 triangles, 2048 texture, grid 160. Counted in Blender 5.1.

| Model | UV pieces, engine | Rebuilt | Rebuilt and joined | Of one triangle | Seconds |
|---|---|---|---|---|---|
| Typewriter | 100,110 | 1,663 | 350 | 23 | 20 |
| Chair | 256,829 | 1,037 | 218 | 18 | 20 |
| Character | 216,365 | 1,575 | 367 | 52 | 12 |

Times were taken with all three running at once; without joining they were 8, 11 and 7 s.

Joining (`merge.rs`) lays neighbouring pieces against each other and keeps the result only if nothing
flips, crosses or stretches too far. `pack.rs` then arranges them.

| Model | Texture in use | Texels in use, before | Now | Stretch, 99% of surface, before | Now |
|---|---|---|---|---|---|
| Typewriter | 54% | 2.83 M | 2.27 M | 1.23 | 1.11 |
| Chair | 46% | 2.83 M | 1.93 M | 1.78 | 1.23 |
| Character | 55% | 2.83 M | 2.31 M | 1.28 | 1.18 |

- Textures are now exactly the size asked for. They used to come out near 2,500 instead of 2,048, so
  there are fewer texels on the model than before: 10 to 17% fewer along each direction.
- Overlap, measured by drawing the map: at most 0.0022% of the pixels in use, about as before.
- The worst single triangle is stretched 3.2 to 5.7 times (before: 5.0 to 16.5).
- `tools/paint_test.py` painted stripes on one piece of each model. They reached no other piece.
  That was done by script; nobody has painted by hand yet.
- Thin sheets now keep 0.3 grid cells of skin where open space lies behind them. At 0.1 the front and
  back poked through each other when triangles were reduced, which made the paper's edges ragged.
  Share of the visible surface facing the wrong way: 0.171% before on the typewriter, 0.000% now.
- The speckle in the engine's own GLB is gone: it came with the shattered UV map.
- A finer grid keeps more detail but costs pieces: typewriter at 256 gave 3,820, chair at 320 gave
  2,975 (both measured before the shell was pulled back to its true size).
- The rebuilt shell is closed. Simplifying leaves a few edges not shared by exactly two triangles
  (18 on the typewriter, 6 on the chair, 24 on the character).

## Colours: the check pictures were dark, not the models

Blender's solid view, which our tools used, shows a mid grey of 0.50 as 0.30. The tools now use even
white light (`tools/lighting.py`, tested by `tools/test_lighting.py`). The textures were not changed:
brightening them would make the models too pale in any correctly lit scene.

Typical (median) brightness, seen from the picture's own angle (`tools/compare_colours.py`):

| Model | Picture | Old check view | Even white light |
|---|---|---|---|
| Typewriter | 0.331 | 0.159 | 0.317 |
| Chair | 0.207 | 0.154 | 0.275 |
| Character | 0.281 | 0.208 | 0.299 |

Without light, our textures and the engine's own are within 0.011 of each other.
The chair's angle was matched only roughly, so its numbers are less exact.
Pictures already contain the light they were taken in, so an exact match is not expected.

## Known limits

- Fine openings close up (the chair's carving), and close parts can touch (typewriter keys).
- Some hues differ from the picture, in the engine's own GLB too: the character's teal coat comes out
  navy, the chair redder, the typewriter's paper more orange, and its red ribbon is missing.
- The chair's gems are grey and some float in the engine's own output as well.
- Some pieces join parts a person would keep apart: the typewriter's paper shares one with the roller.