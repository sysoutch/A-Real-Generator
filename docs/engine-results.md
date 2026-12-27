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
The last two rows used a placeholder colour: carrying colours onto a rebuilt surface is not built.

## Also seen

Colours look darker and speckled in the Blender check compared with the picture.
Cause not examined.
