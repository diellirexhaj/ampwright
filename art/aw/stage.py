"""Scene, camera, light and render settings. The same for every object.

All lengths are in logical pixels of the close-up view (100 % window size); the image has
SCALE pixels per logical pixel. An object stands on z = 0, its front is at y = 0 and it
extends towards +y. One Blender unit is 100 logical pixels.
"""
import math

import bpy
from mathutils import Euler, Vector

U = 0.01                     # Blender units per logical pixel
CABINET = (820, 760, 325, 15)   # what amps stand on, in amp pixels: width, height, depth, setback of the amp
SCALE = 2                    # image pixels per logical pixel
TILT = math.radians(10)      # the camera looks down by this much, everywhere
WALL_GAP = 40                # the wall stands this far behind the back of every object
COS, SIN = math.cos(TILT), math.sin(TILT)


def screen(x, y, z):
    """Where a point lands on the picture plane, in logical pixels, y up."""
    return x, z * COS + y * SIN


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    return scene


def link(obj):
    bpy.context.scene.collection.objects.link(obj)
    return obj


class Frame:
    """The visible rectangle in logical pixels: left, right, bottom, top on the picture plane."""

    def __init__(self, left, right, bottom, top):
        self.left, self.right, self.bottom, self.top = map(round, (left, right, bottom, top))

    @property
    def size(self):
        return (self.right - self.left) * SCALE, (self.top - self.bottom) * SCALE

    def pixel(self, x, y, z):
        sx, sy = screen(x, y, z)
        return (sx - self.left) * SCALE, (self.top - sy) * SCALE


def camera(frame):
    data = bpy.data.cameras.new("camera")
    data.type = "ORTHO"
    w, h = frame.right - frame.left, frame.top - frame.bottom
    data.sensor_fit = "HORIZONTAL"
    data.ortho_scale = w * U
    data.clip_end = 500
    obj = link(bpy.data.objects.new("camera", data))
    obj.rotation_euler = Euler((math.pi / 2 - TILT, 0, 0))
    up, back = Vector((0, SIN, COS)), Vector((0, -COS, SIN))
    centre = Vector((1, 0, 0)) * ((frame.left + frame.right) / 2) + up * ((frame.bottom + frame.top) / 2)
    obj.location = centre * U + back * 60
    scene = bpy.context.scene
    scene.camera = obj
    scene.render.resolution_x, scene.render.resolution_y = w * SCALE, h * SCALE
    scene.render.resolution_percentage = 100
    return obj


def _nodes(tree):
    tree.nodes.clear()
    return tree.nodes, tree.links


def area(name, location, target, size, power, color=(1, 1, 1), spread=180):
    data = bpy.data.lights.new(name, "AREA")
    data.shape = "RECTANGLE"
    data.size, data.size_y = size
    data.energy = power
    data.color = color
    data.spread = math.radians(spread)
    obj = link(bpy.data.objects.new(name, data))
    obj.location = location
    obj.rotation_euler = (Vector(target) - Vector(location)).to_track_quat("-Z", "Y").to_euler()
    return obj


def lights(centre=(0, 0, 2), strength=1.0):
    """Soft key from above, a little to the left, weak fill from the right, thin rim from behind.

    The lamps only light surfaces. What shiny materials mirror are separate glowing cards that
    nothing else sees, so highlights can be shaped without changing the exposure."""
    cx, cy, cz = centre
    at = (cx, cy, cz)
    for obj in (
        area("key", (cx - 2.6, cy - 8.5, cz + 10.0), at, (7.5, 5), 2650 * strength, (1.0, 0.98, 0.95)),
        area("fill", (cx + 10, cy - 11, cz + 2.0), at, (9, 9), 260 * strength, (0.92, 0.96, 1.0)),
        area("rim", (cx + 1.5, cy + 9, cz + 9), (cx, cy + 1, cz), (12, 0.8), 380 * strength, (1.0, 0.99, 0.97)),
    ):
        obj.visible_glossy = False
    card("softbox", (cx - 2.6, cy - 8.5, cz + 10.0), at, (8, 5), 4.2 * strength, "soft")
    card("strip", (cx - 9.5, cy - 7.5, cz + 0.8), (cx, cy + 1, cz), (1.6, 10), 5.0 * strength, "soft")
    card("rimcard", (cx + 1.5, cy + 9, cz + 9), (cx, cy + 1, cz), (14, 1.4), 1.6 * strength, "soft")
    card("overhead", (cx, cy - 2.5, cz + 12), (cx, cy, cz), (18, 5), 8.0 * strength, "soft")
    card("front", (cx, -7.0, cz - 1), (cx, 0, cz - 1), (18, 16), 1.5 * strength, "bands")
    world = bpy.data.worlds.new("world")
    bpy.context.scene.world = world
    world.use_nodes = True
    nodes, links = _nodes(world.node_tree)
    out = nodes.new("ShaderNodeOutputWorld")
    back = nodes.new("ShaderNodeBackground")
    coord = nodes.new("ShaderNodeTexCoord")
    split = nodes.new("ShaderNodeSeparateXYZ")
    ramp = nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[0].color = 0.30, (0.08, 0.08, 0.084, 1)
    ramp.color_ramp.elements[1].position, ramp.color_ramp.elements[1].color = 0.95, (0.62, 0.63, 0.65, 1)
    scale = nodes.new("ShaderNodeMapRange")
    scale.inputs["From Min"].default_value = -1
    links.new(coord.outputs["Generated"], split.inputs[0])
    links.new(split.outputs["Z"], scale.inputs["Value"])
    links.new(scale.outputs[0], ramp.inputs[0])
    links.new(ramp.outputs[0], back.inputs["Color"])
    back.inputs["Strength"].default_value = 0.42 * strength
    links.new(back.outputs[0], out.inputs[0])


BANDS = [(0.00, 0.38), (0.18, 0.38), (0.30, 0.90), (0.37, 0.88), (0.45, 0.42), (0.485, 0.40), (0.50, 0.64),
         (0.53, 0.62), (0.545, 0.40), (0.78, 0.40), (1.00, 0.56)]


def card(name, location, target, size, strength, pattern):
    """A glowing sheet that only reflections see. `soft` fades towards its edges like a softbox,
    `bands` is a wide and a narrow leaning band, the window that metal and acrylic mirror."""
    w, h = size[0] / 2, size[1] / 2
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([(-w, -h, 0), (w, -h, 0), (w, h, 0), (-w, h, 0)], [], [(0, 1, 2, 3)])
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, links = _nodes(mat.node_tree)

    def math_node(op, a, b=None, c=None):
        n = nodes.new("ShaderNodeMath")
        n.operation = op
        for i, value in enumerate((a, b, c)):
            if hasattr(value, "is_output"):
                links.new(value, n.inputs[i])
            elif value is not None:
                n.inputs[i].default_value = value
        return n.outputs[0]

    out = nodes.new("ShaderNodeOutputMaterial")
    glow = nodes.new("ShaderNodeEmission")
    split = nodes.new("ShaderNodeSeparateXYZ")
    links.new(nodes.new("ShaderNodeTexCoord").outputs["Object"], split.inputs[0])
    x, y = split.outputs["X"], split.outputs["Y"]
    if pattern == "soft":
        def side(v, half):
            fade = nodes.new("ShaderNodeMapRange")
            fade.interpolation_type = "SMOOTHSTEP"
            links.new(math_node("ABSOLUTE", v), fade.inputs["Value"])
            for key, value in (("From Min", half), ("From Max", half * 0.35), ("To Min", 0), ("To Max", 1)):
                fade.inputs[key].default_value = value
            return fade.outputs[0]
        level = math_node("MULTIPLY", side(x, w), side(y, h))
    else:
        ramp = nodes.new("ShaderNodeValToRGB")
        ramp.color_ramp.interpolation = "EASE"
        for i, (pos, value) in enumerate(BANDS):
            e = ramp.color_ramp.elements[i] if i < 2 else ramp.color_ramp.elements.new(pos)
            e.position, e.color = pos, (value, value, value, 1)
        leaned = math_node("MULTIPLY_ADD", y, -0.42, x)
        links.new(math_node("MULTIPLY_ADD", leaned, 1 / 10.4, 0.5), ramp.inputs[0])
        level = ramp.outputs[0]
    links.new(level, glow.inputs["Color"])
    glow.inputs["Strength"].default_value = strength
    links.new(glow.outputs[0], out.inputs[0])
    mesh.materials.append(mat)
    obj = link(bpy.data.objects.new(name, mesh))
    obj.location = location
    obj.rotation_euler = (Vector(target) - Vector(location)).to_track_quat("-Z", "Y").to_euler()
    obj.visible_camera = obj.visible_diffuse = obj.visible_shadow = obj.visible_transmission = False
    return obj


def knob_cards():
    """Two extra reflectors for turned faces: they draw the bow-tie highlight of spun metal."""
    card("bow", (-4.5, -9, 5.5), (0, 0, 0), (3.2, 3.2), 11.0, "soft")
    card("bow2", (5.0, -9, -3.0), (0, 0, 0), (2.6, 2.6), 5.0, "soft")


def ground(depth, on_cabinet=None, floor=True):
    """Catches the shadows, so that they end up in the alpha. `depth` is where the wall stands.

    By default the object stands on the floor. With `on_cabinet` (width, height, depth, setback)
    it stands on a cabinet of that size. The cabinet is a catcher too: what is recorded is only
    the shade the object adds, so image over image gives the shadow of the whole stack."""
    base = -on_cabinet[1] * U if on_cabinet else 0
    mat = bpy.data.materials.new("ground")
    mat.use_nodes = True
    shader = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (0.45, 0.45, 0.45, 1)
    shader.inputs["Roughness"].default_value = 1
    shader.inputs["Specular IOR Level"].default_value = 0
    y = depth * U
    shapes = [([(-60, -60, base), (60, -60, base), (60, y, base), (-60, y, base)], [(0, 1, 2, 3)]),
              ([(-60, y, base), (60, y, base), (60, y, 60), (-60, y, 60)], [(0, 1, 2, 3)])]
    if not floor:
        shapes = [([(-60, y, -60), (60, y, -60), (60, y, 60), (-60, y, 60)], [(0, 1, 2, 3)])]
    if on_cabinet:
        w, _, d, setback = (v * U for v in on_cabinet)
        corners = [(sx * w / 2, yy, zz) for sx in (-1, 1) for yy in (-setback, d - setback) for zz in (base, 0)]
        shapes.append((corners, [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]))
    made = []
    for i, (corners, faces) in enumerate(shapes):
        mesh = bpy.data.meshes.new("ground")
        mesh.from_pydata(corners, [], faces)
        mesh.materials.append(mat)
        obj = link(bpy.data.objects.new(f"ground{i}", mesh))
        obj.is_shadow_catcher = True
        obj.visible_glossy = False         # polished tops would mirror a wall that is not in the picture
        made.append(obj)
    return made


def quality(samples, noise=0.01, transparent=True):
    scene = bpy.context.scene
    prefs = bpy.context.preferences.addons["cycles"].preferences
    device = "CPU"
    for kind in ("OPTIX", "CUDA"):
        try:
            prefs.compute_device_type = kind
            prefs.get_devices()
            found = [d for d in prefs.devices if d.type == kind]
        except (TypeError, RuntimeError):
            continue
        if found:
            for d in prefs.devices:
                d.use = d.type == kind
            device = "GPU"
            break
    c = scene.cycles
    c.device = device
    c.samples = samples
    c.use_adaptive_sampling = True
    c.adaptive_threshold = noise
    c.use_denoising = True
    c.denoiser = "OPENIMAGEDENOISE"
    c.denoising_input_passes = "RGB_ALBEDO_NORMAL"
    c.denoising_prefilter = "ACCURATE"
    c.denoising_use_gpu = device == "GPU"
    c.max_bounces = 10
    c.diffuse_bounces = 4
    c.glossy_bounces = 4
    c.transmission_bounces = 8
    c.transparent_max_bounces = 24
    c.caustics_reflective = False
    c.caustics_refractive = False
    c.sample_clamp_indirect = 3
    c.blur_glossy = 0.6
    c.filter_width = 1.3
    c.seed = 7
    render = scene.render
    render.film_transparent = transparent
    render.use_persistent_data = True
    render.image_settings.file_format = "PNG"
    render.image_settings.color_mode = "RGBA" if transparent else "RGB"
    render.image_settings.color_depth = "16"
    render.image_settings.compression = 15
    view = scene.view_settings
    view.view_transform = "AgX"
    view.look = "AgX - Medium High Contrast"
    view.exposure = 0
    return device


def mask_only():
    """Settings for a quick pass of which only the alpha is used: the object without its shadow."""
    c = bpy.context.scene.cycles
    c.use_adaptive_sampling = c.use_denoising = False
    c.samples, c.max_bounces = 64, 0


def shoot(path, border=None):
    """Renders to `path`; `border` is (left, top, right, bottom) in image pixels."""
    render = bpy.context.scene.render
    render.use_border = render.use_crop_to_border = border is not None
    if border:
        w, h = render.resolution_x, render.resolution_y
        render.border_min_x, render.border_max_x = border[0] / w, border[2] / w
        render.border_min_y, render.border_max_y = 1 - border[3] / h, 1 - border[1] / h
    render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
