"""Renders the gallery itself: plaster wall, floor and plinths, 1200 x 760 logical pixels.

    blender -b --factory-startup -P art/room.py -- <out folder> <samples> <name> <lights> [plinths] [junction]

`lights` is a comma-separated list out of base, label, left, amp, right. `plinths` is a list of
left:right:height or "-", `junction` is where wall and floor meet, all in logical pixels."""
import math
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.dont_write_bytecode = True

import bpy  # noqa: E402

from aw import mats, stage  # noqa: E402
from aw.geo import box, mesh_object  # noqa: E402
from aw.stage import U  # noqa: E402

WIDTH, HEIGHT = 1200, 760
JUNCTION = 644              # where wall and floor meet, logical pixels from the top
PLINTH_DEPTH = 112
GAP = 3                     # height of the recess under the wall
AMBIENT = 2.3               # words stand in the corners too: no less than grey 165 there


def plaster():
    s = mats.Shader("plaster", (0.46, 0.462, 0.464), 0.92)
    s.set("Specular IOR Level", 0.1)
    slow = s.noise(s.coords(), 0.35, 3, 0.55)
    trowel = s.noise(s.coords((1, 1, 1.4)), 1.6, 3, 0.5, 0.3)
    s.set("Base Color", s.mix(s.span(slow, 0.3, 0.7, 0, 1, True), (0.442, 0.444, 0.446), (0.470, 0.471, 0.472)))
    s.set("Normal", s.bump(trowel, 1.2, 0.05))
    return s.mat


def concrete():
    s = mats.Shader("floor", (0.27, 0.27, 0.271), 0.40)
    slow = s.noise(s.coords((1, 0.25, 1)), 0.5, 2, 0.5)
    fine = s.noise(s.coords((1, 0.25, 1)), 14, 4, 0.65)
    s.set("Base Color", s.mix(s.math("ADD", s.math("MULTIPLY", slow, 0.6), s.math("MULTIPLY", fine, 0.4)),
                              (0.262, 0.262, 0.263), (0.284, 0.284, 0.284)))
    s.set("Specular IOR Level", 0.35)
    return s.mat


def spot(x, aim_z, power, angle, reach=2000, high=1250, lean=-420, color=(1.0, 0.985, 0.962)):
    """A track light under the ceiling. Wide and blended to the rim, so that the pool has no edge."""
    data = bpy.data.lights.new("spot", "SPOT")
    data.energy, data.color = power, color
    data.spot_size, data.spot_blend = math.radians(angle), 1.0
    data.shadow_soft_size = 1.1
    obj = stage.link(bpy.data.objects.new("spot", data))
    obj.location = ((x + lean) * U, -reach * U, high * U)
    aim = stage.Vector((x * U, 0, aim_z * U)) - obj.location
    obj.rotation_euler = aim.to_track_quat("-Z", "Y").to_euler()
    return obj


LIGHTS = {
    "label": lambda: spot(230, 500, 11000, 21),
    "left": lambda: spot(222, 160, 21000, 21),
    "amp": lambda: spot(600, 200, 36000, 30),
    "right": lambda: spot(978, 160, 21000, 21),
    "close": lambda: spot(600, 110, 46000, 46),
}


def main():
    out, samples, name, lights, *rest = sys.argv[sys.argv.index("--") + 1:]
    started = time.time()
    stage.reset()
    plinths = [p for p in (rest[0] if rest else "-").split(",") if p != "-"]
    junction = int(rest[1]) if len(rest) > 1 else JUNCTION
    frame = stage.Frame(0, WIDTH, junction - HEIGHT, junction)
    stage.camera(frame)
    # The wall ends a finger above the floor, over a dark recess: the shadow gap of a gallery.
    box(-3000, 4200, 0, 20, GAP, 2600, plaster(), r=0, name="wall")
    box(-3000, 4200, 9, 20, 0, GAP, mats.plain("recess", (0.06, 0.06, 0.06), 0.9), r=0, name="recess")
    mesh_object("floor", [(-3000, -4000, 0), (4200, -4000, 0), (4200, 20, 0), (-3000, 20, 0)], [(0, 1, 2, 3)], concrete(), False)
    white = mats.powder("plinth", (0.74, 0.742, 0.744), 0.6)
    for item in plinths:
        left, right, height = (float(v) for v in item.split(":"))
        box(left + 5, right - 5, -PLINTH_DEPTH + 7, 0, 0, 6, mats.plain("gap", (0.02, 0.02, 0.02)), r=0)
        box(left, right, -PLINTH_DEPTH, 0, 5, height, white, r=0.7)
    world = bpy.data.worlds.new("world")
    bpy.context.scene.world = world
    world.use_nodes = True
    back = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    back.inputs["Color"].default_value = (0.985, 0.99, 1.0, 1)
    back.inputs["Strength"].default_value = AMBIENT
    for key in lights.split(","):
        if key in LIGHTS:
            LIGHTS[key]()
    stage.quality(int(samples), transparent=False)
    if name.startswith("test"):
        bpy.context.scene.render.resolution_percentage = 33
    stage.shoot(Path(out) / f"{name}.png")
    print("DONE", name, round(time.time() - started, 1), "s")


main()
