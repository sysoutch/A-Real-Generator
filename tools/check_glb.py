"""Judges a generated GLB inside Blender: textures, UV map, size, and pictures of it.

blender -b --factory-startup -P tools/check_glb.py -- <model.glb> <output folder>
"""
import json
import math
import os
import sys

import bpy
import numpy as np
from mathutils import Vector

VIEW_AZIMUTHS = (0, 90, 180, 270)   # degrees around the up axis
VIEW_ELEVATION = 20
RENDER_SIZE = 640
UV_SIZE = 1024


def load(path):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=path)
    meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    assert len(meshes) == 1, f"expected one mesh, found {len(meshes)}"
    return meshes[0]


def texture_names(obj):
    """Which material inputs are fed by an image."""
    found = {}
    bsdf = next(n for n in obj.active_material.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    for socket in ("Base Color", "Metallic", "Roughness"):
        pending = [link.from_node for link in bsdf.inputs[socket].links]
        while pending:
            node = pending.pop()
            if node.type == "TEX_IMAGE":
                found[socket] = list(node.image.size)
                break
            pending += [link.from_node for i in node.inputs for link in i.links]
    return found


def uv_islands(mesh):
    """Counts connected pieces in UV space and returns the triangles' UVs."""
    uvs = np.empty(len(mesh.loops) * 2, dtype=np.float32)
    mesh.uv_layers.active.data.foreach_get("uv", uvs)
    uvs = uvs.reshape(-1, 2)
    parent = {}

    def find(k):
        while parent.setdefault(k, k) != k:
            parent[k] = parent[parent[k]]
            k = parent[k]
        return k

    triangles = []
    for poly in mesh.polygons:
        loops = list(poly.loop_indices)
        keys = [(round(float(uvs[i][0]), 5), round(float(uvs[i][1]), 5)) for i in loops]
        for key in keys[1:]:
            parent[find(key)] = find(keys[0])
        triangles.append(uvs[loops])
    sizes = {}
    for tri in triangles:
        root = find((round(float(tri[0][0]), 5), round(float(tri[0][1]), 5)))
        sizes[root] = sizes.get(root, 0) + 1
    return sorted(sizes.values(), reverse=True), triangles


def save_uv_layout(triangles, path):
    canvas = np.ones((UV_SIZE, UV_SIZE, 4), dtype=np.float32)
    for tri in triangles:
        for a, b in ((0, 1), (1, 2), (2, 0)):
            start, end = tri[a] * (UV_SIZE - 1), tri[b] * (UV_SIZE - 1)
            steps = int(max(abs(end - start).max(), 1)) + 1
            points = np.clip(np.linspace(start, end, steps).astype(int), 0, UV_SIZE - 1)
            canvas[points[:, 1], points[:, 0], :3] = 0.1
    image = bpy.data.images.new("uv", UV_SIZE, UV_SIZE, alpha=True)
    image.pixels.foreach_set(canvas.ravel())
    image.filepath_raw, image.file_format = path, "PNG"
    image.save()


def render_views(obj, folder):
    scene = bpy.context.scene
    corners = [obj.matrix_world @ Vector(c) for c in obj.bound_box]
    centre = sum(corners, Vector()) / 8
    radius = max((c - centre).length for c in corners)
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = radius * 2.1
    scene.collection.objects.link(camera)
    scene.camera = camera
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.display.shading.light = "STUDIO"
    scene.display.shading.color_type = "TEXTURE"
    scene.render.resolution_x = scene.render.resolution_y = RENDER_SIZE
    scene.view_settings.view_transform = "Standard"
    for azimuth in VIEW_AZIMUTHS:
        a, e = math.radians(azimuth), math.radians(VIEW_ELEVATION)
        direction = Vector((math.sin(a) * math.cos(e), -math.cos(a) * math.cos(e), math.sin(e)))
        camera.location = centre + direction * radius * 4
        camera.rotation_euler = (-direction).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = os.path.join(folder, f"view_{azimuth:03d}.png")
        bpy.ops.render.render(write_still=True)


def main():
    model, folder = sys.argv[sys.argv.index("--") + 1:]
    os.makedirs(folder, exist_ok=True)
    obj = load(model)
    mesh = obj.data
    assert mesh.uv_layers, "no UV map"
    textures = texture_names(obj)
    missing = {"Base Color", "Metallic", "Roughness"} - set(textures)
    assert not missing, f"no texture on: {sorted(missing)}"
    sizes, triangles = uv_islands(mesh)
    report = {
        "triangles": len(mesh.polygons),
        "vertices": len(mesh.vertices),
        "textures": textures,
        "uv_islands": len(sizes),
        "uv_islands_single_triangle": sum(1 for s in sizes if s == 1),
        "share_of_triangles_in_100_biggest_islands": round(sum(sizes[:100]) / len(mesh.polygons), 3),
    }
    save_uv_layout(triangles, os.path.join(folder, "uv_layout.png"))
    render_views(obj, folder)
    with open(os.path.join(folder, "report.json"), "w") as handle:
        json.dump(report, handle, indent=2)
    print("REPORT", json.dumps(report))


main()
