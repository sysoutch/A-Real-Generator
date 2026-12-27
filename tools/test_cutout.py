"""Checks the background removal against objects whose outline is known.

blender -b --factory-startup --python-exit-code 1 -P tools/test_cutout.py -- <cutout.exe> <model.onnx> <folder> <cut-out picture.png> [...]

Puts each object on a cluttered background and on one close to its own colour, removes the
background again, and compares. Writes <folder>/<n>_<background>_in.png and _out.png.
"""
import os
import subprocess
import sys

import bpy
import numpy as np

SOLID = 0.5
LEAST_MATCH = 0.95     # shared area over joint area
MOST_BLEED = 0.05      # mean colour error on the pixels kept
SHAPES = 220


def read(path):
    image = bpy.data.images.load(path, check_existing=False)
    image.colorspace_settings.name = "Non-Color"
    image.alpha_mode = "CHANNEL_PACKED"
    width, height = image.size
    data = np.empty(width * height * 4, dtype=np.float32)
    image.pixels.foreach_get(data)
    bpy.data.images.remove(image)
    return data.reshape(height, width, 4)


def write(pixels, path):
    image = bpy.data.images.new("out", pixels.shape[1], pixels.shape[0], alpha=True)
    image.colorspace_settings.name = "Non-Color"
    image.pixels.foreach_set(pixels.astype(np.float32).ravel())
    image.filepath_raw, image.file_format = path, "PNG"
    image.save()
    bpy.data.images.remove(image)


def cluttered(height, width, random):
    """Overlapping boxes and discs in all colours."""
    picture = np.full((height, width, 3), 0.5, dtype=np.float32)
    ys, xs = np.mgrid[0:height, 0:width]
    for i in range(SHAPES):
        cx, cy, r = random.uniform(0, width), random.uniform(0, height), random.uniform(0.02, 0.12) * width
        inside = (abs(xs - cx) < r) & (abs(ys - cy) < r / 2) if i % 2 else (xs - cx) ** 2 + (ys - cy) ** 2 < r * r
        picture[inside] = random.uniform(0.05, 0.95, 3)
    return picture


def similar(height, width, colour):
    """A smooth backdrop in the object's own average colour."""
    fall = np.linspace(0.8, 1.3, height, dtype=np.float32)[:, None, None]
    return np.clip(np.broadcast_to(colour, (height, width, 3)) * fall, 0, 1)


def main():
    program, model, folder, *pictures = sys.argv[sys.argv.index("--") + 1:]
    os.makedirs(folder, exist_ok=True)
    random = np.random.default_rng(1)
    failed = []
    for n, path in enumerate(pictures):
        known = read(path)
        rgb, alpha = known[..., :3], known[..., 3:]
        inside = alpha[..., 0] > SOLID
        height, width = inside.shape
        for name, back in (("cluttered", cluttered(height, width, random)),
                           ("similar", similar(height, width, rgb[inside].mean(0)))):
            source, result = (os.path.join(folder, f"{n}_{name}_{end}.png") for end in ("in", "out"))
            write(np.dstack([rgb * alpha + back * (1 - alpha), np.ones((height, width))]), source)
            said = subprocess.run([program, model, source, result], capture_output=True, text=True)
            assert said.returncode == 0, said.stderr
            cut = read(result)
            assert cut.shape == known.shape, "the test pictures must be small enough not to be resized"
            kept = cut[..., 3] > SOLID
            match = (kept & inside).sum() / (kept | inside).sum()
            bleed = abs(cut[..., :3] - rgb)[kept & inside].mean()
            print("CUTOUT", os.path.basename(path), name, f"match {match:.3f} colour error {bleed:.3f}", said.stdout.strip())
            if match < LEAST_MATCH or bleed > MOST_BLEED:
                failed.append(f"{n} {name}")
    assert not failed, f"poor cutouts: {failed}"
    print("CUTOUT passed")


main()
