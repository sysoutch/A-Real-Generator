"""Checks that a rendered surface comes out in the colour it was given.

blender -b --factory-startup --python-exit-code 1 -P tools/test_lighting.py -- <scratch folder> [solid]

With "solid" it tests Blender's solid view instead, which is expected to fail.
"""
import os
import sys

import bpy
import numpy as np
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lighting

SIZE = 128
# Stored (sRGB) values: a dark, a middle and a light colour.
COLOURS = {"dark green": (0.12, 0.28, 0.16), "grey": (0.5, 0.5, 0.5), "paper": (0.9, 0.82, 0.7)}
TOLERANCE = 0.02


def rendered(colour, solid, path):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.mesh.primitive_uv_sphere_add(segments=64, ring_count=32)
    bpy.ops.object.shade_smooth()
    image = bpy.data.images.new("colour", 8, 8)
    image.pixels.foreach_set(np.tile(np.array([*colour, 1], dtype=np.float32), 64))
    material = bpy.data.materials.new("material")
    if material.node_tree is None:
        material.use_nodes = True
    nodes = material.node_tree.nodes
    texture = nodes.new("ShaderNodeTexImage")
    texture.image = image
    bsdf = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")
    # Fully matt: any gloss mirrors some white and rightly lightens dark colours.
    bsdf.inputs["Specular IOR Level"].default_value = 0
    material.node_tree.links.new(texture.outputs["Color"], bsdf.inputs["Base Color"])
    nodes.active = texture
    bpy.context.object.data.materials.append(material)

    scene = bpy.context.scene
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    camera.data.type, camera.data.ortho_scale = "ORTHO", 2.2
    camera.location = (0, -5, 0)
    camera.rotation_euler = Vector((0, 1, 0)).to_track_quat("-Z", "Y").to_euler()
    scene.collection.objects.link(camera)
    scene.camera = camera
    scene.render.resolution_x = scene.render.resolution_y = SIZE
    lighting.show_true_colours(scene)
    if solid:
        lighting.show_shape(scene)
        scene.display.shading.color_type = "TEXTURE"
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)

    result = bpy.data.images.load(path)
    result.colorspace_settings.name = "Non-Color"
    pixels = np.empty(SIZE * SIZE * 4, dtype=np.float32)
    result.pixels.foreach_get(pixels)
    pixels = pixels.reshape(-1, 4)
    return np.median(pixels[pixels[:, 3] > 0.9][:, :3], axis=0)


folder, *mode = sys.argv[sys.argv.index("--") + 1:]
failed = []
for name, colour in COLOURS.items():
    seen = rendered(colour, "solid" in mode, os.path.join(folder, "lighting_test.png"))
    off = float(np.abs(seen - np.array(colour)).max())
    print("LIGHTING", name, "given", colour, "seen", [round(float(v), 3) for v in seen], "off by", round(off, 3))
    if off > TOLERANCE:
        failed.append(name)
assert not failed, f"wrong colour on: {failed}"
print("LIGHTING passed")
