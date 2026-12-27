"""How our Blender tools light a model.

Blender's solid view uses dim built-in lamps that make every model look about a third too
dark. Even white light from all sides shows a surface in the colour its texture holds.
"""
import bpy

SAMPLES = 32
SEED = 0


def show_true_colours(scene):
    """Full materials in even white light, the background left transparent."""
    world = bpy.data.worlds.new("even white light")
    if world.node_tree is None:   # Blender 6 always has one and drops the switch
        world.use_nodes = True
    background = world.node_tree.nodes["Background"]
    background.inputs["Color"].default_value = (1, 1, 1, 1)
    background.inputs["Strength"].default_value = 1
    scene.world = world
    scene.render.engine = "CYCLES"
    scene.cycles.samples, scene.cycles.seed = SAMPLES, SEED
    scene.render.film_transparent = True
    scene.render.image_settings.color_mode = "RGBA"
    scene.view_settings.view_transform = "Standard"


def show_shape(scene):
    """Plain grey with strong shading, for judging geometry only."""
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.display.shading.light = "STUDIO"
    scene.display.shading.color_type = "SINGLE"


def show_plain_texture(scene):
    """The stored colours with no light at all."""
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.display.shading.light = "FLAT"
    scene.display.shading.color_type = "TEXTURE"
    scene.view_settings.view_transform = "Standard"
