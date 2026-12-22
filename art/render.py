"""Renders one object or one sprite. Runs inside Blender:

    blender -b --factory-startup -P art/render.py -- object amp/brit-plexi <out folder> [samples]
    blender -b --factory-startup -P art/render.py -- sprite knob/ebony <out folder> [samples] [frames]

Writes 16-bit PNG files and a .json with the measurements. build.py calls this and turns the
results into the files the interface loads."""
import json
import math
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.dont_write_bytecode = True

import bpy  # noqa: E402

from aw import mats, parts, stage  # noqa: E402
from objects import OBJECTS  # noqa: E402

FRAMES = 61
MARGIN = {"left": 60, "right": 110, "bottom": 64, "top": 30}     # room for the shadows
DROP = 110          # amps get more room below, for the shadow they throw past the cabinet they stand on


def setup(on, key):
    stage.reset()
    mats.forget()
    parts.PRINT.clear()
    return OBJECTS[key](on)


def render_object(key, out, samples, crop=None, draft=False):
    started = time.time()
    spec = setup(False, key)
    w, h, depth = spec["body"]
    hung = spec.get("hung", False)
    _, top = stage.screen(0, depth, h)
    low = -MARGIN["bottom"] - (DROP if key.startswith("amp/") else 0)
    frame = stage.Frame(-w / 2 - MARGIN["left"], w / 2 + MARGIN["right"], low, top + MARGIN["top"])
    if hung:                                        # small, and its shadow stays close
        frame = stage.Frame(-w / 2 - 24, w / 2 + 40, -40, top + 16)
    name = key.replace("/", "_")
    info = {
        "id": key, "size": frame.size,
        "body": [*frame.pixel(-w / 2, depth, h), w * stage.SCALE, top * stage.SCALE],
        "floor_y": frame.pixel(0, 0, 0)[1],
        "wall_y": frame.pixel(0, depth + stage.WALL_GAP, 0)[1],
        "controls": [dict(id=i, kind=k, sprite=s, center=frame.pixel(x, y, z)) for i, k, s, x, y, z in spec["controls"]],
        "labels": [dict(text=p["text"], at=frame.pixel(p["x"], p["y"], p["z"]), size=p["size"] * stage.SCALE,
                        color=p["color"], align=p["align"]) for p in parts.PRINT],
    }
    for c in info["controls"]:
        c["travel"] = round(spec.get("travel", 0) * stage.COS * stage.SCALE) if c["kind"] == "fader" else 0
    if "stand" in spec:
        info["stand_y"] = round(frame.pixel(0, *spec["stand"])[1], 1)
    if "screen" in spec:
        x0, x1, z0, z1, y = spec["screen"]
        (left, up), (right, down) = frame.pixel(x0, y, z1), frame.pixel(x1, y, z0)
        info["screen"] = [round(left), round(up), round(right - left), round(down - up)]

    keep = float(spec.get("shadows", True))
    if 0 < keep < 1:
        info["knob_shadow"] = keep

    def shot(path, border=None, mask=False):
        unseen = []
        for i, k, s, x, y, z in spec["controls"]:
            if k != "fader":                        # a fader moves, so its shadow comes with the cap
                made = parts.control_part(s)
                parts.move(made, x, y, z)
                for p in made:                      # not seen, but its shadow and reflection are
                    p.visible_camera = p.visible_transmission = False
                    p.visible_shadow = keep > 0
                    unseen.append(p)
        stage.camera(frame)
        stage.lights(centre=(0, 0, h * stage.U / 2))
        catchers = stage.ground(depth if hung else depth + stage.WALL_GAP, floor=not hung)
        info["device"] = stage.quality(samples)
        stage.shoot(path, border)
        if mask and 0 < keep < 1:               # once more without the shadows, build.py mixes the two
            for p in unseen:
                p.visible_shadow = False
            stage.shoot(out / f"{name}.flat.png")
        if mask:
            for obj in catchers:
                obj.hide_render = True
            if key.startswith("amp/") and not draft:    # in the room an amp stands on its cabinet
                on_cabinet = stage.ground(360, stage.CABINET)
                bpy.context.scene.cycles.samples = min(samples, 96)
                stage.shoot(out / f"{name}.stacked.png")
                for obj in on_cabinet:
                    obj.hide_render = True
            stage.mask_only()
            stage.shoot(out / f"{name}.mask.png", border)

    if crop:
        shot(out / f"{name}.crop.png", crop)
        return
    shot(out / f"{name}.png", mask=True)
    if "lit" in spec and not draft:
        x0, x1, z0, z1 = spec["lit"]
        left, up = frame.pixel(x0, 0, z1)
        right, down = frame.pixel(x1, 0, z0)
        border = [round(v) for v in (left, up, right, down)]
        spec = setup(True, key)
        shot(out / f"{name}.lit.png", border)
        info["lit"] = border
    info["seconds"] = round(time.time() - started, 1)
    (out / f"{name}.json").write_text(json.dumps(info, indent=1))
    print("DONE", key, info["seconds"], "s on", info["device"])


def render_sprite(sprite, out, samples, frames):
    """All frames of one control, seen on its own under the same light."""
    started = time.time()
    if sprite in parts.KNOBS:
        half = math.ceil(parts.KNOBS[sprite][1] / 2 * 1.06 + 5)
        low, high = -half, half + math.ceil(parts.KNOBS[sprite][1] * 0.4 * stage.SIN)
        states = [k / (frames - 1) for k in range(frames)] if frames > 1 else [0.5]
    else:
        half, low, high = {"power/bat": (22, -42, 52), "power/foot": (38, -38, 42), "lamp/jewel": (13, -13, 14), "fader/cap": (30, -40, 30)}[sprite]
        states = [None] if sprite == "fader/cap" else [False, True]
    name = sprite.replace("/", "_")
    frame = stage.Frame(-half, half, low, high)
    turning, device = None, ""
    for k, state in enumerate(states):
        if turning is None:
            stage.reset()
            mats.forget()
            made = parts.control_part(sprite, state)
            # What the control stands on: unseen, but it returns light the way a panel does.
            panel = parts.box(-150, 150, 0.5, 4, -150, 150, mats.plain("return", (0.10, 0.10, 0.09), 0.6), r=0)
            panel.visible_camera = False
            stage.camera(frame)
            stage.lights(centre=(0, 0, 0))
            device = stage.quality(samples)
            if sprite in parts.KNOBS:                # turn the knob, leave everything else alone
                stage.knob_cards()
                turning = made[0].parent
        else:
            turning.rotation_euler.y = math.radians((state - 0.5) * parts.SWEEP)
        stage.shoot(out / f"{name}.{k:02d}.png")
    ox, oy = frame.pixel(0, 0, 0)
    info = {"id": sprite, "cell": frame.size, "origin": [ox, oy], "frames": len(states),
            "seconds": round(time.time() - started, 1), "device": device}
    (out / f"{name}.json").write_text(json.dumps(info, indent=1))
    print("DONE", sprite, info["seconds"], "s on", device)


def main():
    kind, key, out, *rest = sys.argv[sys.argv.index("--") + 1:]
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    samples = int(rest[0]) if rest else 256
    if kind == "object":
        render_object(key, out, samples)
    elif kind == "draft":                           # one pass with the lamp on, for a first look
        real = OBJECTS[key]
        OBJECTS[key] = lambda on: real(True)
        render_object(key, out, samples, draft=True)
    elif kind == "crop":                            # detail check: left,top,right,bottom in image pixels
        render_object(key, out, samples, [int(v) for v in rest[1].split(",")])
    else:
        render_sprite(key, out, samples, int(rest[1]) if len(rest) > 1 else FRAMES)


main()
