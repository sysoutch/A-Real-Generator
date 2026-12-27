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

Picture to raw mesh, one run each, loading included. The rebuild step adds 7 to 11 s.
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
Default settings: 50,000 triangles, 2048 texture target, grid 160. Counted in Blender 5.1.

| Model | UV pieces, engine | UV pieces, rebuilt | Pieces of one triangle | Seconds |
|---|---|---|---|---|
| Typewriter | 100,110 | 1,663 | 331 | 8 |
| Chair | 256,829 | 1,037 | 161 | 11 |
| Character | 216,365 | 1,575 | 291 | 7 |

Times were taken with all three running at once.

- The speckle in the engine's own GLB is gone: it came with the shattered UV map.
- A finer grid keeps more detail but costs pieces: typewriter at 256 gave 3,820, chair at 320 gave
  2,975 (both measured before the shell was pulled back to its true size).
- The rebuilt shell is closed. Simplifying leaves a few edges not shared by exactly two triangles
  (29 on the typewriter, 3 on the chair).

## Known limits

- Fine openings close up (the chair's carving), and close parts can touch (typewriter keys).
- The edges of the typewriter's paper come out ragged.
- Colours are darker than the picture, in the engine's GLB too. Cause not examined.
- The chair's gems are grey and some float in the engine's own output as well.
- Still over 1,000 pieces per model. Repainting them by hand in Blender has not been tried.