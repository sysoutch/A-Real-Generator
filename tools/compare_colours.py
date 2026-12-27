"""Compares models' colours with the picture they were made from, seen from the same angle.

blender -b --factory-startup -P tools/compare_colours.py -- <picture.png> <out prefix> <a.glb> [<b.glb> ...]

Finds the angle whose outline fits the picture best, then renders each model there two ways:
"unlit" (the plain texture) and "lit" (full materials in even white light).
Prints brightness, and how far the colour tones are off (0 is equal, about 5 is easy to see),
over the pixels that picture and model share. Writes
<prefix>_picture.png and <prefix>_<n>_<way>.png, all framed alike.
"""
import json
import math
import os
import sys

import bpy
import numpy as np
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lighting
import tones

SIZE = 512
SEARCH_SIZE = 128
SOLID = 0.9             # alpha above which a pixel belongs to the object
LUMA = np.array([0.2126, 0.7152, 0.0722])


def read(path):
    image = bpy.data.images.load(path, check_existing=False)
    image.colorspace_settings.name = "Non-Color"   # keep the stored values
    width, height = image.size
    data = np.empty(width * height * 4, dtype=np.float32)
    image.pixels.foreach_get(data)
    bpy.data.images.remove(image)
    return data.reshape(height, width, 4)


def write(pixels, path):
    image = bpy.data.images.new("out", pixels.shape[1], pixels.shape[0], alpha=True)
    image.pixels.foreach_set(pixels.astype(np.float32).ravel())
    image.filepath_raw, image.file_format = path, "PNG"
    image.save()
    bpy.data.images.remove(image)


def framed(rgba, size):
    """Cuts out the object, scales its longer side to `size`, and centres it on a square."""
    ys, xs = np.nonzero(rgba[..., 3] > SOLID)
    crop = rgba[ys.min():ys.max() + 1, xs.min():xs.max() + 1]
    height, width = crop.shape[:2]
    scale = size / max(height, width)
    h, w = max(1, round(height * scale)), max(1, round(width * scale))
    rows = np.minimum(((np.arange(h) + 0.5) / scale).astype(int), height - 1)
    columns = np.minimum(((np.arange(w) + 0.5) / scale).astype(int), width - 1)
    out = np.zeros((size, size, 4), dtype=np.float32)
    top, left = (size - h) // 2, (size - w) // 2
    out[top:top + h, left:left + w] = crop[rows][:, columns]
    return out


class Stage:
    def __init__(self, model):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.ops.import_scene.gltf(filepath=model)
        self.scene = scene = bpy.context.scene
        corners = [o.matrix_world @ Vector(c) for o in scene.objects if o.type == "MESH" for c in o.bound_box]
        lo, hi = (Vector([pick(c[k] for c in corners) for k in range(3)]) for pick in (min, max))
        self.centre, self.radius = (lo + hi) / 2, (hi - lo).length / 2
        self.camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
        self.camera.data.type, self.camera.data.ortho_scale = "ORTHO", self.radius * 2
        scene.collection.objects.link(self.camera)
        scene.camera = self.camera
        scene.render.film_transparent = True
        scene.render.image_settings.color_mode = "RGBA"

    def render(self, view, way, size, path):
        a, e = (math.radians(v) for v in view)
        direction = Vector((math.sin(a) * math.cos(e), -math.cos(a) * math.cos(e), math.sin(e)))
        self.camera.location = self.centre + direction * self.radius * 4
        self.camera.rotation_euler = (-direction).to_track_quat("-Z", "Y").to_euler()
        scene = self.scene
        scene.render.resolution_x = scene.render.resolution_y = size
        (lighting.show_plain_texture if way == "unlit" else lighting.show_true_colours)(scene)
        scene.render.filepath = path
        bpy.ops.render.render(write_still=True)
        return framed(read(path), size)


def find_view(stage, picture, path):
    """The angle where outline and colours fit best; outline alone cannot tell front from back."""
    target = framed(picture, SEARCH_SIZE)
    inside = target[..., 3] > SOLID

    def misfit(view):
        seen = stage.render(view, "unlit", SEARCH_SIZE, path)
        covered = seen[..., 3] > SOLID
        both, either = inside & covered, inside | covered
        colour = np.abs(seen[both][:, :3] - target[both][:, :3]).mean()
        return 1 - both.sum() / either.sum() + colour

    best = min(((misfit((a, e)), a, e) for a in range(0, 360, 20) for e in (0, 20, 40)))
    for step in (10, 5, 3):
        _, a, e = best
        best = min([best] + [(misfit((a + i * step, e + j * step)), a + i * step, e + j * step)
                             for i in (-1, 0, 1) for j in (-1, 0, 1) if (i, j) != (0, 0)])
    return best


def describe(rgb):
    light = rgb @ LUMA
    result = {f"p{p}": round(float(np.percentile(light, p)), 3) for p in (10, 50, 90)}
    result["mean"] = round(float(light.mean()), 3)
    result["mean_rgb"] = [round(float(v), 3) for v in rgb.mean(0)]
    return result


def main():
    picture_path, prefix, *models = sys.argv[sys.argv.index("--") + 1:]
    picture = read(picture_path)
    framed_picture = framed(picture, SIZE)
    view = None
    for n, model in enumerate(models):
        stage = Stage(model)
        if view is None:
            misfit, *view = find_view(stage, picture, f"{prefix}_search.png")
            print("COLOUR view", view, "misfit", round(float(misfit), 3))
            write(framed_picture, f"{prefix}_picture.png")
        for way in ("unlit", "lit"):
            path = f"{prefix}_{n}_{way}.png"
            seen = stage.render(view, way, SIZE, path)
            write(seen, path)
            both = (seen[..., 3] > SOLID) & (framed_picture[..., 3] > SOLID)
            if way == "unlit":
                print("COLOUR", n, "picture", json.dumps(describe(framed_picture[both][:, :3])))
            tone = tones.tone_distance(seen, framed_picture, both)[0]
            print("COLOUR", n, way, "tone off by", round(tone, 2), json.dumps(describe(seen[both][:, :3])))


main()
