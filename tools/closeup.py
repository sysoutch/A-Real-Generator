"""Renders the same close-up of several GLBs, to compare small details.

blender -b --factory-startup -P tools/closeup.py -- <out.png prefix> <azimuth> <x> <y> <size> <a.glb> [<b.glb> ...]

x and y are the middle of the close-up and size its width, all as shares of the model's
longest side, measured from the model's middle. Writes <prefix>_<n>_texture.png and <prefix>_<n>_shape.png.
"""
import math
import sys

import bpy
from mathutils import Vector

ELEVATION = 20
RENDER_SIZE = 600


def render(path, azimuth, x, y, size, output):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=path)
    obj = next(o for o in bpy.context.scene.objects if o.type == "MESH")
    corners = [obj.matrix_world @ Vector(c) for c in obj.bound_box]
    centre = sum(corners, Vector()) / 8
    longest = max(max(c[k] for c in corners) - min(c[k] for c in corners) for k in range(3))

    a, e = math.radians(azimuth), math.radians(ELEVATION)
    direction = Vector((math.sin(a) * math.cos(e), -math.cos(a) * math.cos(e), math.sin(e)))
    rotation = (-direction).to_track_quat("-Z", "Y")
    scene = bpy.context.scene
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = size * longest
    camera.rotation_euler = rotation.to_euler()
    camera.location = centre + direction * longest * 4 + rotation @ Vector((x, y, 0)) * longest
    scene.collection.objects.link(camera)
    scene.camera = camera
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.render.resolution_x = scene.render.resolution_y = RENDER_SIZE
    scene.view_settings.view_transform = "Standard"
    scene.display.shading.light = "STUDIO"
    for name, color in (("texture", "TEXTURE"), ("shape", "SINGLE")):
        scene.display.shading.color_type = color
        scene.render.filepath = f"{output}_{name}.png"
        bpy.ops.render.render(write_still=True)


def main():
    prefix, azimuth, x, y, size, *models = sys.argv[sys.argv.index("--") + 1:]
    for i, model in enumerate(models):
        render(model, float(azimuth), float(x), float(y), float(size), f"{prefix}_{i}")


main()
