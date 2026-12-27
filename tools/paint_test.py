"""Tries repainting a model through its UV map, the way a person would in Blender.

blender -b --factory-startup -P tools/paint_test.py -- <model.glb> <out prefix> <x> <y>

Paints stripes on the texture area of the one UV piece seen from the front at (x, y), both
as shares of the model's longest side from its middle. Writes <prefix>_painted.png, and
<prefix>_pieces.png with every piece in its own colour. Fails if paint lands anywhere else.
"""
import math
import sys

import bpy
import numpy as np
from mathutils import Vector

RENDER_SIZE = 900
STRIPE = 24   # texels
ELEVATION = 20


def island_of_each_face(mesh, uvs):
    parent = list(range(len(uvs)))

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    seen = {}
    for i, uv in enumerate(uvs):
        key = (round(float(uv[0]), 6), round(float(uv[1]), 6))
        parent[find(i)] = find(seen.setdefault(key, i))
    for poly in mesh.polygons:
        first, *rest = poly.loop_indices
        for i in rest:
            parent[find(i)] = find(first)
    return np.array([find(p.loop_start) for p in mesh.polygons])


def texels(triangle, size):
    lo = np.floor(triangle.min(0)).astype(int)
    hi = np.minimum(np.ceil(triangle.max(0)).astype(int) + 1, size)
    x, y = np.meshgrid(np.arange(lo[0], hi[0]), np.arange(lo[1], hi[1]))
    a, b, c = triangle
    area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    if abs(area) < 1e-9:
        return x[:0], y[:0]
    px, py = x + 0.5, y + 0.5
    wb = ((px - a[0]) * (c[1] - a[1]) - (py - a[1]) * (c[0] - a[0])) / area
    wc = ((b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0])) / area
    inside = (wb > 0) & (wc > 0) & (wb + wc < 1)
    return x[inside], y[inside]


def main():
    model, prefix, x, y = sys.argv[sys.argv.index("--") + 1:]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=model)
    obj = next(o for o in bpy.context.scene.objects if o.type == "MESH")
    mesh = obj.data
    uvs = np.empty(len(mesh.loops) * 2, dtype=np.float32)
    mesh.uv_layers.active.data.foreach_get("uv", uvs)
    uvs = uvs.reshape(-1, 2)
    islands = island_of_each_face(mesh, uvs)

    corners = [obj.matrix_world @ Vector(c) for c in obj.bound_box]
    centre = sum(corners, Vector()) / 8
    longest = max(max(c[k] for c in corners) - min(c[k] for c in corners) for k in range(3))
    e = math.radians(ELEVATION)
    direction = Vector((0, -math.cos(e), math.sin(e)))
    rotation = (-direction).to_track_quat("-Z", "Y")
    eye = centre + direction * longest * 4

    start = eye + rotation @ Vector((float(x), float(y), 0)) * longest
    to_object = obj.matrix_world.inverted()
    hit, _, _, face = obj.ray_cast(to_object @ start, to_object.to_3x3() @ -direction)
    assert hit, "nothing there to paint"

    nodes = obj.active_material.node_tree.nodes
    bsdf = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")
    source = bsdf.inputs["Base Color"].links[0].from_node
    while source.type != "TEX_IMAGE":
        source = next(link.from_node for i in source.inputs for link in i.links)
    image = source.image
    size = np.array(image.size)
    pixels = np.empty(size[0] * size[1] * 4, dtype=np.float32)
    image.pixels.foreach_get(pixels)
    pixels = pixels.reshape(size[1], size[0], 4)
    pieces, painted = pixels.copy(), pixels.copy()

    chosen = islands[face]
    random = np.random.default_rng(1)
    colours = {i: random.uniform(0.2, 1.0, 3) for i in np.unique(islands)}
    owner = np.full((size[1], size[0]), -1)
    for poly, island in zip(mesh.polygons, islands):
        px, py = texels(uvs[list(poly.loop_indices)] * size, size)
        owner[py, px] = island
        pieces[py, px, :3] = colours[island]
    rows, columns = np.nonzero(owner == chosen)
    stripes = ((rows + columns) // STRIPE) % 2 == 0
    painted[rows, columns, :3] = np.where(stripes[:, None], (0.95, 0.1, 0.6), (1.0, 0.95, 0.2))

    others = (owner != chosen) & (owner != -1)
    assert np.array_equal(painted[others], pixels[others]), "paint landed on another piece"
    print("PAINTED", len(rows), "texels on a piece with", int((islands == chosen).sum()), "triangles,",
          len(colours), "pieces in total")

    scene = bpy.context.scene
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = longest * 1.25
    camera.rotation_euler, camera.location = rotation.to_euler(), eye
    scene.collection.objects.link(camera)
    scene.camera = camera
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.display.shading.light, scene.display.shading.color_type = "STUDIO", "TEXTURE"
    scene.render.resolution_x = scene.render.resolution_y = RENDER_SIZE
    scene.view_settings.view_transform = "Standard"
    for node in nodes:
        node.select = False
    source.select, nodes.active = True, source
    for name, picture in (("painted", painted), ("pieces", pieces)):
        image.pixels.foreach_set(picture.ravel())
        image.update()
        scene.render.filepath = f"{prefix}_{name}.png"
        bpy.ops.render.render(write_still=True)


main()
