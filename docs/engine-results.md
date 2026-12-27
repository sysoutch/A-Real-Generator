# 3D engine on Windows: results so far

RTX 3090, CUDA 12.6, MSVC 14.44. Test picture: the engine's sample typewriter.

## Works

- Builds with one small patch (`engines/patches/0001-windows-msvc.patch`).
- Picture to GLB with base colour and metallic/roughness textures. Shape is very good.

## Speed (512 setting): 234 s in total, 13.3 GB peak graphics memory

| Step | Seconds |
|---|---|
| Loading | 6 |
| Rough shape | 50 |
| Detailed shape | 67 |
| Colours and materials | 60 |
| UV map and textures | 21 |

The default ("auto") setting was stopped unfinished after 17 minutes.
The rough-shape step runs at about 4.5 s per step; the engine's published figure on an RTX 3060 is
about 20 s for all twelve steps. Cause not found yet.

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