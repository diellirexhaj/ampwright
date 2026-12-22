"""Pictures for the website: the same objects as in the app, photographed in a black studio.
Runs inside Blender:

    blender -b --factory-startup -P art/studio.py -- <out folder> <shot,shot,...|all> [samples] [scale]
    blender -b --factory-startup -P art/studio.py -- <out folder> knobs:<amp,amp,...> [samples] [scale]

Writes 16-bit PNG files; pictures.py turns them into what the website loads. The second form
photographs the knobs of an amp in every position, so that they can be turned on the page."""
import json
import math
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.dont_write_bytecode = True

import bpy  # noqa: E402
from bpy_extras.object_utils import world_to_camera_view  # noqa: E402
from mathutils import Vector  # noqa: E402

from aw import mats, parts, stage  # noqa: E402
from objects import OBJECTS  # noqa: E402

U = stage.U
FONT = HERE.parent / "assets" / "fonts" / "Inter-Medium.ttf"
AMPS = ["brit-plexi", "brit-800", "us-clean", "us-high-gain", "us-lead", "us-tweed", "brit-chime", "brit-loud-clean", "solid-state-clean"]
WITH = {"brit-plexi": "4x12-green", "brit-800": "4x12-v30", "us-clean": "2x12-us", "us-high-gain": "4x12-v30", "us-lead": "4x12-green",
        "us-tweed": "4x10-tweed", "brit-chime": "2x12-blue", "brit-loud-clean": "4x12-green", "solid-state-clean": "2x12-solid"}


# ---- putting things there ------------------------------------------------------------------
def lettering(p):
    data = bpy.data.curves.new("label", "FONT")
    data.body = p["text"]
    data.font = bpy.data.fonts.load(str(FONT), check_existing=True)
    data.size = p["size"] * U
    data.align_x = {"CENTER": "CENTER", "LEFT": "LEFT", "RIGHT": "RIGHT"}[p["align"]]
    obj = stage.link(bpy.data.objects.new("label", data))
    obj.location = (p["x"] * U, (p["y"] - 0.35) * U, p["z"] * U)
    obj.rotation_euler = (math.pi / 2, 0, 0)
    obj.visible_shadow = obj.visible_glossy = obj.visible_diffuse = False
    color = p["color"]
    data.materials.append(mats.ink(color) if isinstance(color, str) and color in ("ivory", "black") else mats.plain("label", tuple(color)[:3]))
    return obj


def put(key, at=(0, 0, 0), turn=0.0, on=True, scale=1.0, knobs=None):
    """Builds an object with its controls and lettering and stands it at `at`."""
    before = set(bpy.data.objects)
    parts.PRINT.clear()
    spec = OBJECTS[key](on)
    for i, (name, kind, sprite, x, y, z) in enumerate(spec["controls"]):
        state = (knobs or {}).get(name, 0.5) if kind == "knob" else on if kind in ("power", "lamp") else None
        parts.move(parts.control_part(sprite, state), x, y, z)
    for p in parts.PRINT:
        lettering(p)
    root = stage.link(bpy.data.objects.new(key, None))
    bpy.context.view_layer.update()
    for obj in set(bpy.data.objects) - before - {root}:
        if obj.parent is None:
            obj.parent = root
    root.location, root.rotation_euler, root.scale = at, (0, 0, math.radians(turn)), (scale,) * 3
    bpy.context.view_layer.update()
    return spec, root


def warmth(x, y, z, power, size=0.25):
    data = bpy.data.lights.new("warmth", "POINT")
    data.energy, data.color, data.shadow_soft_size = power, (1.0, 0.42, 0.12), size
    obj = stage.link(bpy.data.objects.new("warmth", data))
    obj.location = (x, y, z)
    obj.visible_camera = obj.visible_glossy = False


def rig(amp, cab, at=(0, 0, 0), turn=0.0, on=True, knobs=None):
    """An amp on its cabinet, as wide as it is in the app."""
    spec, root = put(f"cab/{cab}", at, turn, on)
    scale = 660 / 820
    height = spec["body"][1] * U
    put(f"amp/{amp}", (at[0], at[1] + 0.05, at[2] + height), turn, on, scale, knobs)
    return height


def ignite(factor=3.2):
    """Wires and lamps glow harder here than in the app: the room around them is dark."""
    for mat in bpy.data.materials:
        for node in mat.node_tree.nodes if mat.node_tree else ():
            for socket in node.inputs:
                if socket.name in ("Emission Strength", "Strength") and node.type in ("EMISSION", "BSDF_PRINCIPLED") and not socket.is_linked:
                    socket.default_value *= factor


# ---- the studio ----------------------------------------------------------------------------
def studio(floor=0.0, wall=9.0, rough=0.28, glow=0.02, warm=False):
    """Black floor that mirrors a little, and a wall that is only there as a faint glow."""
    ignite()
    for mat in bpy.data.materials:                       # the lamps behind would shine onto the back panel
        if mat.name.startswith("interior"):
            shader = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
            shader.inputs["Base Color"].default_value = (0, 0, 0, 1)
            shader.inputs["Specular IOR Level"].default_value = 0
    for obj in bpy.data.objects:                         # the sheet in front of the valves mirrors the empty studio
        if obj.name.startswith("acrylic"):
            obj.hide_render = True
    mat = bpy.data.materials.new("studio")
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    shader = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (0.012, 0.012, 0.013, 1)
    shader.inputs["Specular IOR Level"].default_value = 0.5
    noise = nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value, noise.inputs["Detail"].default_value = 1.7, 8
    ramp = nodes.new("ShaderNodeMapRange")
    ramp.inputs["To Min"].default_value, ramp.inputs["To Max"].default_value = rough - 0.07, rough + 0.10
    links.new(nodes.new("ShaderNodeTexCoord").outputs["Object"], noise.inputs["Vector"])
    links.new(noise.outputs[0], ramp.inputs[0])
    links.new(ramp.outputs[0], shader.inputs["Roughness"])
    mesh = bpy.data.meshes.new("floor")
    mesh.from_pydata([(-80, -8.8, floor), (80, -8.8, floor), (80, 60, floor), (-80, 60, floor)], [], [(0, 1, 2, 3)])
    mesh.materials.append(mat)
    stage.link(bpy.data.objects.new("floor", mesh))
    back = mats.plain("backdrop", (0.035, 0.035, 0.038), 0.9)
    mesh = bpy.data.meshes.new("wall")
    mesh.from_pydata([(-80, wall, -20), (80, wall, -20), (80, wall, 60), (-80, wall, 60)], [], [(0, 1, 2, 3)])
    mesh.materials.append(back)
    stage.link(bpy.data.objects.new("wall", mesh))
    world = bpy.data.worlds.new("world")
    bpy.context.scene.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (glow, glow, glow * 1.06, 1)


def light(centre, key=1.0, rim=1.0, back=1.0, front=1.0, side=-1, wide=6.0):
    """Dark, but every edge drawn: a long lamp above and behind, a soft one from the front at one
    side, and a small pool of light on the wall."""
    cx, cy, cz = centre
    a = stage.area("key", (cx + side * 6.5, cy - 11, cz + 6.0), (cx, cy, cz - 0.3), (5, 5), 1250 * key, (1.0, 0.96, 0.91), 60)
    b = stage.area("top", (cx, cy + 1.6, cz + 7.5), (cx, cy + 0.2, cz), (wide * 2, 1.4), 1900 * rim, (0.95, 0.98, 1.0), 110)
    c = stage.area("kick", (cx - side * (wide + 6), cy + 4.4, cz + 3.0), (cx, cy + 0.4, cz + 0.8), (1.2, 6), 2600 * rim, (0.80, 0.89, 1.0), 46)
    d = stage.area("kick2", (cx + side * (wide + 6), cy + 4.4, cz + 3.0), (cx, cy + 0.4, cz + 0.8), (1.2, 6), 1500 * rim, (1.0, 0.86, 0.70), 46)
    e = stage.area("pool", (cx, cy + 5.0, cz + 4.0), (cx, cy + 9, cz + 0.5), (3, 1), 26 * back, (0.92, 0.95, 1.0), 100)
    for obj in (a, b, c, d, e):
        obj.visible_camera = False
    a.visible_glossy = e.visible_glossy = False
    stage.card("overhead", (cx, cy - 4.5, cz + 11), (cx, cy, cz), (20, 5), 5.0 * front, "soft")
    stage.card("strip", (cx + side * 9.5, cy - 7.5, cz + 0.8), (cx, cy + 1, cz), (1.6, 12), 9.0 * front, "soft")
    stage.card("front", (cx, cy - 8.6, cz + 0.3), (cx, cy, cz + 0.3), (24, min(9, cz * 2 + 0.4)), 1.0 * front, "bands")


def camera(eye, at, lens, size, focus=None, fstop=None, shift=(0, 0)):
    data = bpy.data.cameras.new("camera")
    data.lens, data.sensor_width, data.clip_end = lens, 36, 500
    data.shift_x, data.shift_y = shift
    if focus:
        data.dof.use_dof = True
        data.dof.focus_distance = (Vector(focus) - Vector(eye)).dot((Vector(at) - Vector(eye)).normalized())
        data.dof.aperture_fstop = fstop
        data.dof.aperture_blades = 9
    obj = stage.link(bpy.data.objects.new("camera", data))
    obj.location = eye
    obj.rotation_euler = (Vector(at) - Vector(eye)).to_track_quat("-Z", "Y").to_euler()
    scene = bpy.context.scene
    scene.camera = obj
    scene.render.resolution_x, scene.render.resolution_y = size


# ---- the pictures --------------------------------------------------------------------------
def amp_shot(name):
    def shot():
        spec, _ = put(f"amp/{name}", knobs=dict(gain=0.7, bass=0.45, middle=0.55, treble=0.62, presence=0.6, master=0.5))
        studio(rough=0.2)
        light((0, 1, 2.0), front=1.2)
        camera((0, -26, 2.5), (0, 1.0, 1.62), 82, (2400, 1200))
        if name == "brit-plexi":
            for x in (-2.6, 0.2, 1.4, 2.6):
                warmth(x, 0.6, 2.5, 9)
        return spec["controls"]
    return shot


def stack():
    rig("brit-plexi", "4x12-green", knobs=dict(gain=0.7))
    put("mic/dynamic", (1.45, -2.6, 0), turn=-14)
    studio()
    light((0, 1.2, 4.6), rim=1.1)
    camera((-8.5, -25, 5.6), (0, 1.0, 4.15), 72, (1800, 2000))
    warmth(-2.0, 0.5, 7.3, 22)
    warmth(1.0, 0.5, 7.4, 34)


def wall_of_amps():
    """Three rigs side by side, the middle one in front."""
    rig("brit-plexi", "4x12-green", (0, 0, 0), knobs=dict(gain=0.75))
    rig("us-high-gain", "4x12-v30", (-8.0, 2.2, 0), 9)
    rig("brit-chime", "2x12-blue", (8.0, 2.2, 0), -9)
    studio(wall=14)
    light((0, 1.0, 4.4), key=1.5, rim=1.3, wide=11)
    camera((0, -30, 3.2), (0, 1.0, 4.0), 45, (2800, 1240))


def controls():
    put("amp/brit-plexi", knobs=dict(gain=0.82, bass=0.42, middle=0.6, treble=0.7, presence=0.5, master=0.35))
    studio()
    light((-2, 0.5, 1.6), front=1.3)
    camera((-6.6, -7.2, 2.55), (-1.55, 0.1, 1.0), 62, (2400, 1350), focus=(-2.9, 0, 0.95), fstop=0.10)


def valves():
    put("amp/brit-plexi", knobs=dict(gain=0.82))
    studio()
    light((1, 0.8, 2.2), key=0.32, rim=0.7, front=0.35)
    camera((-2.6, -8.0, 3.0), (1.05, 1.2, 2.18), 66, (2400, 1350), focus=(0.74, 1.24, 2.2), fstop=0.09)
    for x in (0.2, 1.3, 2.4):
        warmth(x, 0.7, 2.6, 14)


def cabinet():
    rig("brit-800", "4x12-v30", (0, 0, 0), 0)
    put("mic/dynamic", (-1.25, -2.3, 0.0), turn=10)
    put("mic/ribbon", (1.15, -2.9, 0.0), turn=-6)
    put("mic/condenser", (3.0, -3.3, 0.0), turn=-14)
    studio()
    light((0, -0.5, 3.0), key=1.1, front=0.9)
    camera((-4.0, -18.5, 3.1), (3.3, -0.6, 2.75), 52, (2400, 1350), focus=(0.4, -2.4, 3), fstop=0.12)


def row_of(keys, pitch, eye, lens):
    def shot():
        middle = (len(keys) - 1) / 2
        for i, key in enumerate(keys):
            put(key, ((i - middle) * pitch, abs(i - middle) * 0.16, 0), turn=-(i - middle) * 3.0)
        studio(wall=11, rough=0.2)
        light((0, 0.6, 2.4), key=1.35, rim=1.0, front=0.8, wide=len(keys) * pitch / 2 + 1)
        camera(eye, (0, 0.6, 2.5), lens, (2800, 740))
    return shot


def pickup():
    put("pickup/humbucker", (0, 0, 0), turn=0)
    studio()
    light((0, 0, 0.6))
    camera((-2.6, -4.6, 2.2), (0, 0, 0.6), 80, (2000, 1200), focus=(0, 0, 0.6), fstop=0.08)


DRIVES = ["round-fuzz", "treble-boost", "transparent-overdrive", "green-overdrive", "hard-distortion", "octave-fuzz", "big-fuzz", "clean-boost"]
EFFECTS = [k for k in OBJECTS if k.split("/")[0] in ("delay", "reverb", "mod")]
SHOTS = {"stack": stack, "wall": wall_of_amps, "controls": controls, "valves": valves, "cabinet": cabinet,
         "drives": row_of([f"drive/{d}" for d in DRIVES], 3.5, (0, -30, 4.2), 36),
         "effects": row_of(EFFECTS[:9], 3.5, (0, -30, 4.2), 32),
         **{f"amp-{a}": amp_shot(a) for a in AMPS}}


FRAMES = 41


def knobs(amp, out, samples, percent):
    """The strip of the picture with the knobs, once for each position, all knobs turned alike."""
    stage.reset()
    mats.forget()
    made = {}
    real = parts.control_part

    def noting(sprite, state=None):
        new = real(sprite, state)
        if sprite in parts.KNOBS:
            made[len(made)] = (sprite, new[0].parent)
        return new

    parts.control_part = noting
    controls = [c for c in SHOTS[f"amp-{amp}"]() if c[1] == "knob"]
    parts.control_part = real
    stage.quality(samples, 0.01, transparent=False)
    scene = bpy.context.scene
    scene.cycles.blur_glossy = 0.3
    scene.render.resolution_percentage = percent
    scene.view_settings.look = "AgX - Punchy"
    w, h = (round(v * percent / 100) for v in (scene.render.resolution_x, scene.render.resolution_y))
    bpy.context.view_layer.update()
    places = []
    for (name, _, sprite, *_), (_, group) in zip(controls, made.values()):
        at = group.matrix_world.translation
        d = parts.KNOBS[sprite][1] * U
        centre = world_to_camera_view(scene, scene.camera, at)
        edge = world_to_camera_view(scene, scene.camera, at + Vector((d / 2, 0, 0)))
        places.append(dict(id=name, x=centre.x * w, y=(1 - centre.y) * h, r=(edge.x - centre.x) * w))
    pad = 1.75
    box = [min(p["x"] - p["r"] * pad for p in places), min(p["y"] - p["r"] * pad for p in places),
           max(p["x"] + p["r"] * pad for p in places), max(p["y"] + p["r"] * pad for p in places)]
    box = [round(v) for v in box]
    scene.render.use_border = scene.render.use_crop_to_border = True
    scene.render.border_min_x, scene.render.border_max_x = box[0] / w, box[2] / w
    scene.render.border_min_y, scene.render.border_max_y = 1 - box[3] / h, 1 - box[1] / h
    for k in range(FRAMES):
        for _, group in made.values():
            group.rotation_euler.y = math.radians((k / (FRAMES - 1) - 0.5) * parts.SWEEP)
        scene.render.filepath = str(out / f"{amp}.{k:02d}.png")
        bpy.ops.render.render(write_still=True)
    (out / f"{amp}.json").write_text(json.dumps(dict(size=[w, h], box=box, frames=FRAMES, sweep=parts.SWEEP, knobs=places)))
    print("DONE knobs", amp, flush=True)


def main():
    out, which, *rest = sys.argv[sys.argv.index("--") + 1:]
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    samples = int(rest[0]) if rest else 256
    percent = int(rest[1]) if len(rest) > 1 else 100
    if which.startswith("knobs:"):
        for amp in which.removeprefix("knobs:").split(","):
            knobs(amp, out, samples, percent)
        return
    for name in SHOTS if which == "all" else which.split(","):
        started = time.time()
        stage.reset()
        mats.forget()
        SHOTS[name]()
        device = stage.quality(samples, 0.01, transparent=False)
        c = bpy.context.scene.cycles
        c.blur_glossy = 0.3
        bpy.context.scene.render.resolution_percentage = percent
        bpy.context.scene.view_settings.look = "AgX - Punchy"
        stage.shoot(out / f"{name}.png")
        print("DONE", name, round(time.time() - started, 1), "s on", device, flush=True)


main()
