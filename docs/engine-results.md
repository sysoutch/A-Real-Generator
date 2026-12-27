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

The engine's default ("auto") is 1024. Stopped after 17 minutes before the speed fix; see the tones section for times now.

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

## Colour tones: paint several versions, keep the closest

The engine's colours change a lot with the random seed, on the same shape. Score: how far the tones are
from the picture, ignoring brightness (`tools/tones.py`; teal against navy is about 22). Even white
light, the picture's own angle.

| Model | Seed 0 (before) | 512, range of seeds 0 to 6 | 1024, range of seeds 0 to 4 | Kept from seeds 0 to 3 |
|---|---|---|---|---|
| Character | 6.27 | 6.01 to 7.26 | 6.25 to 6.77 | 6.01 (seed 1) |
| Chair | 7.24 | 4.46 to 7.24 | 4.04 to 6.05 | 4.55 (seed 3) |
| Typewriter | 4.91 | 4.21 to 7.73 | 5.36 to 6.99 | 4.21 (seed 3) |

- `scripts/make-model.ps1 -Picture P -Name N` makes the shape once, paints four versions and keeps the
  closest. Chair: 183 s in all. Each extra version takes 21 to 33 s (chair, character), about 60 s (typewriter).
- 1024 ("auto") gives finer shapes: separate typewriter keys, more holes in the chair's carving. Its colours
  are not better overall. Full runs: 218 s (character), 192 s (chair), 833 s (typewriter, 23.8 of 24 GB used).
- The score is one number for the whole model. A small part can still be wrong in the version kept, and
  the character's scores lie close together, so look at `out/N_versions.png` too.
- Three pictures only; four versions were chosen after seeing their results.

## From a sentence or any picture

`make-model.ps1 -Prompt "an old brass lantern" -Name lantern` or `-Picture any.jpg -Name lantern`.
Set up once with `setup-image-engine.ps1` and `download-models.ps1` (about 12 GB; fixed versions, checked by SHA-256).

| Step | Made with | Licence | Time |
|---|---|---|---|
| Sentence to picture | stable-diffusion.cpp, Z-Image-Turbo, Qwen3-4B | MIT, Apache-2.0, Apache-2.0 | 9 to 11 s |
| Background removal (`crates/cutout`) | BiRefNet, ONNX Runtime | MIT, MIT | 12 to 19 s, on the processor |

| Full run | Total | Peak graphics memory |
|---|---|---|
| Lantern, from a sentence | 180 s | 11.7 GB |
| Dragon, from a sentence | 164 s | 11.8 GB |
| Teapot, from a cluttered kitchen picture | 217 s | 12.6 GB |

- `tools/test_cutout.py` puts the three sample objects on a cluttered background and on one close to
  their own colour. The outline found matches the true one by 97.5 to 99.8% (shared over joint area).
- Words are added to the prompt so that the object is whole, alone and on a plain background;
  `make-picture.ps1 -ExactPrompt` leaves them out.
- The kitchen picture was itself generated. No real photo has been tried yet.
- The cut-out picture goes to the 3D engine with transparency, not on black as first planned: the engine
  removes black backgrounds by colour, which could eat into dark objects.

## Torn holes and inside-out UV pieces

The engine tore holes up to about 7 grid cells wide into the teapot's thin wall, which showed as black
spots. `rooms.rs` now closes a hollow when its gaps are at most 1.5% of its walls. Measured: tears 0.7%
or less, real openings 2.9% or more (vents, gaps between keys). Set from six models, so other shapes may
fall on the wrong side.

xatlas sometimes hands over a piece with a small hole turned inside out, which then covers itself.
Such pieces are now taken apart and joined again. `cargo run --release --example check_uv -- a.t2mesh`:

| Model | Pieces before | Now | Overlap before | Now |
|---|---|---|---|---|
| Typewriter | 350 | 345 | 0.0005% | 0.0002% |
| Chair | 218 | 198 | 0.0022% | 0.0012% |
| Character | 367 | 345 | 0.0015% | 0.0001% |
| Lantern | 137 | 119 | 0.0001% | 0.0000% |
| Teapot | 67 | 54 | 0.0004% | 0.0000% |
| Dragon | 90 | 90 | 0.0003% | 0.0000% |

The character's worst single triangle is now stretched 10.9 times (before: 3.2); for 99% of its surface
it is 1.18, as before.

## The app window

- Picking the closest colours moved from Blender into the app (`crates/core/src/compare.rs`), 0.2 s for four
  versions. On the lantern, teapot, dragon and chair it keeps the same version as Blender did. The reflected
  light has to be part of it: with plain texture colours it picked wrongly for three of the four.
- Engines are tied to the app, so they end even when it crashes; otherwise one would go on filling the
  graphics card.
- Two tractors from the same sentence took 230 s and 326 s with four colour versions (other tests ran during the
  second). The first has 50,000 triangles, 199 UV pieces and all textures in Blender.
- A teapot from a cluttered generated picture: 149 s with two versions, 114 s with one. The version marked
  closest had blotchy blue paint, and the other one looked cleaner, so the choice is not always the nicest.
- The optimised build crashed the compiler at random on this computer (illegal instruction, once stuck for over
  8 minutes). With "thin" link-time optimisation the one build tried so far went through. The cause is not
  proven. The processor is an i9-13900KF, a series with known stability faults; the BIOS already has Intel's
  fix (microcode 0x12F), but that does not repair a chip that was damaged before it.
- Not tried in the window yet: a finished model at Fine quality, a model from a real photo, a real mouse drag.

## Real photos

Six photos from Wikimedia Commons (CC0 or public domain): backpack, chair, drill in pieces, mug, soft toy behind
a chair, dark watering can. Only reading them and removing the background is tested; no models were made yet.

- The background removal kept each whole object, also the chair's openings and thin straps. Two things that
  overlap stay together: the toy with its chair, the watering can with a flower pot.
- Photos used to shrink to 1024 before the object was cut out. Now 2048 is kept and the object is cropped before
  it shrinks. The object's longer side went from 317 to 638 pixels (watering can), 564 to 924 (mug), 585 to 922
  (toy), 753 to 926 (chair). The outlines stay 98 to 99.8% the same.
- HEIC, AVIF, TIFF and GIF are read by Windows. The HEIC samples were written by Windows itself, with the
  rotation an iPhone stores added by hand; no file straight from an iPhone was tried.

## Known limits

- Glass does not become see-through: the lantern's green glass has whitish patches.
- The side the picture does not show is made up: the teapot has brownish smudges on its back.

- Fine openings close up (the chair's carving), and close parts can touch (typewriter keys).
- Some tones still differ in the versions kept: the character's trousers lose red and the gloves turn grey,
  the typewriter's paper is darker, the chair's legs are pinker than brass.
- The chair's gems do not match the picture's colours, and some float, in the engine's own output as well.
- Some pieces join parts a person would keep apart: the typewriter's paper shares one with the roller.