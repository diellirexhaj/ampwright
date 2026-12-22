"""Builds the images of the interface. Runs with plain Python (numpy, OpenCV, Pillow), which starts
Blender once per object, below normal priority and never twice at the same time.

    python art/build.py draft amp/brit-800 ...     quick look: one PNG per object in <work>/look
    python art/build.py render [ids or groups]     final renders into <work>; without ids whatever is missing
    python art/build.py room                       the gallery itself, wall and floor
    python art/build.py pack                       <work> -> assets/ui/*.webp and manifest.toml
    python art/build.py sheet <file.png>           all packed objects on one picture

<work> is $AMPWRIGHT_ART_WORK, or the folder "ampwright-art" in the temporary directory.
The path of Blender is $BLENDER, or its usual place on Windows, or "blender".
`pack` and `sheet` use $AMPWRIGHT_PICTURES instead of assets/ui if it is set, as crates/ui does."""
import json
import math
import os
import re
import subprocess
import sys
import tempfile
import time
import tomllib
from pathlib import Path

import cv2
import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
ASSETS = Path(os.environ.get("AMPWRIGHT_PICTURES") or HERE.parent / "assets" / "ui")
FONT = HERE.parent / "assets" / "fonts" / "Inter-Medium.ttf"
WORK = Path(os.environ.get("AMPWRIGHT_ART_WORK") or Path(tempfile.gettempdir()) / "ampwright-art")
WINDOWS = Path(r"C:\Program Files\Blender Foundation\Blender 5.2\blender.exe")
BLENDER = os.environ.get("BLENDER") or (str(WINDOWS) if WINDOWS.exists() else "blender")

SAMPLES = 256
FRAMES, ROOM_FRAMES, COLUMNS = 61, 31, 8
STACK, PEDAL = 345, 0.23            # room view: width of amp and cabinet, scale of everything on a plinth
INK = {"ivory": (240, 236, 226), "black": (17, 16, 15)}


def room_scale(key):
    group = key.split("/")[0]
    return {"amp": STACK / 820, "cab": STACK / 660, "mic": STACK / 660, "pickup": 0.5}.get(group, PEDAL)


def flat(key):
    return key.replace("/", "_")


def blender(*args):
    started = time.time()
    flags = {"creationflags": subprocess.BELOW_NORMAL_PRIORITY_CLASS} if os.name == "nt" else {}
    done = subprocess.run([BLENDER, "-b", "--factory-startup", "-P", str(HERE / args[0]), "--", *map(str, args[1:])],
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", **flags)
    ok = "DONE" in done.stdout and "Traceback" not in done.stdout
    if not ok:
        print("\n".join(line for line in done.stdout.splitlines() if "HIP" not in line)[-2500:])
    print("ok  " if ok else "FAIL", *args[1:3], f"{time.time() - started:.0f} s", flush=True)
    return ok


def catalogue():
    """Ids of all objects, read from the registries without starting Blender."""
    ids = []
    for file in ("amps", "cabs", "drives", "effects", "mics", "pickups"):
        source = HERE / "objects" / f"{file}.py"
        if source.exists():
            text = source.read_text(encoding="utf-8")
            group = re.search(r'f"(\w+)/\{key\}"', text)
            table = text[text.index("OBJECTS = "):]
            ids += [k if "/" in k else f"{group.group(1)}/{k}" for k in re.findall(r'"([\w/-]+)":', table)]
    return ids


def read(path):
    image = cv2.imread(str(path), cv2.IMREAD_UNCHANGED)
    if image is None:
        raise FileNotFoundError(path)
    return image.astype(np.float32) / 65535


def soften(shot, mask, other=None, strength=0.62, fade=90, floor=0.10):
    """Separates the shadow from the object with the help of the mask, makes it lighter and lets it
    end before the edge of the picture. Takes straight alpha, returns premultiplied alpha.
    `other` is a second render whose shadow is to be used instead."""
    solid, alpha = np.clip(mask[..., 3], 0, 1), np.clip(shot[..., 3], 0, 1)
    rgb = shot[..., :3] * alpha[..., None]
    if other is not None:
        alpha = np.clip(other[..., 3], 0, 1)
    shade = np.where(solid < 0.999, 1 - (1 - alpha) / np.maximum(1 - solid, 1e-3), 0)
    shade = np.clip((shade - floor) / (1 - floor), 0, 1)
    h, w = solid.shape

    def ease(n):
        t = np.clip(np.minimum(np.arange(n), n - 1 - np.arange(n)) / fade, 0, 1)
        return t * t * (3 - 2 * t)

    shade = shade * strength * ease(w)[None, :] * ease(h)[:, None]
    return np.dstack([rgb, solid + (1 - solid) * shade]).astype(np.float32)


def shrink(image, scale):
    """Resizes premultiplied pixels and brings back the bite that averaging takes away."""
    size = max(1, round(image.shape[1] * scale)), max(1, round(image.shape[0] * scale))
    small = cv2.resize(image, size, interpolation=cv2.INTER_AREA)
    sharp = small + (small - cv2.GaussianBlur(small, (0, 0), 0.8)) * 0.35
    out = np.clip(sharp, 0, 1)
    out[..., 3] = small[..., 3]
    return out


def linear(v):
    return np.where(v <= 0.04045, v / 12.92, ((np.maximum(v, 0) + 0.055) / 1.055) ** 2.4)


def luminance(bgr):
    return linear(bgr) @ np.array([0.0722, 0.7152, 0.2126])


def letter_box(item):
    """Left, top, right and bottom of a label in the picture."""
    wide, (x, y) = ImageFont.truetype(str(FONT), item["size"]).getlength(item["text"]), item["at"]
    left = x - {"CENTER": wide / 2, "LEFT": 0, "RIGHT": wide}[item["align"]]
    return round(left), round(y - item["size"] * 0.73), round(left + wide), round(y + 2)


def even(image, labels, contrast=5.0, most=1.35):
    """Where a shadow or a highlight runs behind a label, makes the surface there a little lighter or
    darker, so that the letters reach a contrast of 4.5 to 1. Never by more than `most`."""
    out = image.copy()
    for item in labels:
        left, top, right, bottom = letter_box(item)
        area = np.zeros(image.shape[:2], np.float32)
        area[top - 8:bottom + 8, left - 12:right + 12] = 1
        area = cv2.GaussianBlur(area, (0, 0), 9)
        ground = luminance(cv2.GaussianBlur(out[..., :3], (0, 0), 6))
        ink = luminance(np.array([c / 255 for c in reversed(INK[item["color"]])]))
        if item["color"] == "black":
            gain = np.clip((contrast * (ink + 0.05) - 0.05) / np.maximum(ground, 1e-3), 1, most)
        else:
            gain = np.clip(((ink + 0.05) / contrast - 0.05) / np.maximum(ground, 1e-3), 1 / most, 1)
        out[..., :3] *= ((1 + (gain - 1) * area) ** (1 / 2.3))[..., None]       # light, as steps of the picture
    out[..., :3] = np.minimum(out[..., :3], out[..., 3:])
    return out.astype(np.float32)


def lettering(image, labels):
    """Prints the labels on a premultiplied image."""
    if not labels:
        return image
    h, w = image.shape[:2]
    out = even(image, labels)
    for color, ink in INK.items():
        layer = Image.new("L", (w, h), 0)
        draw = ImageDraw.Draw(layer)
        for item in (i for i in labels if i["color"] == color):
            anchor = {"CENTER": "ms", "LEFT": "ls", "RIGHT": "rs"}[item["align"]]
            draw.text(tuple(item["at"]), item["text"], font=ImageFont.truetype(str(FONT), item["size"]), fill=255, anchor=anchor)
        cover = np.asarray(layer, np.float32)[..., None] / 255
        paint = np.array([*(c / 255 for c in reversed(ink)), 1], np.float32)
        out = out * (1 - cover) + paint * cover
    return out


def over(base, top, x, y):
    """Lays premultiplied `top` over `base` in place; parts outside are ignored."""
    h, w = top.shape[:2]
    x0, y0, x1, y1 = max(x, 0), max(y, 0), min(x + w, base.shape[1]), min(y + h, base.shape[0])
    if x0 < x1 and y0 < y1:
        part, spot = top[y0 - y:y1 - y, x0 - x:x1 - x], base[y0:y1, x0:x1]
        n = spot.shape[2]
        spot[:] = part[..., :n] + spot * (1 - part[..., 3:4])


def premultiplied(path):
    image = read(path)
    image[..., :3] *= image[..., 3:]
    return image


def frames_of(sprite, folder=None):
    return sorted((folder or WORK).glob(flat(sprite) + ".[0-9][0-9].png"))


def info_of(key):
    return json.loads((WORK / f"{flat(key)}.json").read_text())


def body(key, stacked=False):
    """The finished picture of an object without knobs and lettering."""
    shot, mask, other = read(WORK / f"{flat(key)}.png"), read(WORK / f"{flat(key)}.mask.png"), None
    keep = info_of(key).get("knob_shadow")
    if keep:
        flat_ = read(WORK / f"{flat(key)}.flat.png")
        shot = flat_ + (shot - flat_) * keep
    if stacked:
        other = read(WORK / f"{flat(key)}.stacked.png")
    return soften(shot, mask, other, fade=36 if key.startswith("pickup/") else 90)


def dressed(key, on=True, values=None, stacked=False, letters=True):
    """An object as the interface shows it: with lamp, knobs and lettering."""
    info, image = info_of(key), body(key, stacked)
    if on and "lit" in info and (WORK / f"{flat(key)}.lit.png").exists():
        left, top, right, bottom = info["lit"]
        image[top:bottom, left:right] = premultiplied(WORK / f"{flat(key)}.lit.png")[:bottom - top, :right - left]
    if letters:
        image = lettering(image, info["labels"])
    for k, c in enumerate(info["controls"]):
        frames = frames_of(c["sprite"])
        if not frames:
            continue
        origin = info_of(c["sprite"])["origin"]
        if c["kind"] == "knob":
            value = (values or {}).get(c["id"], (0.62, 0.40, 0.55, 0.70, 0.35, 0.50)[k % 6])
            frame, drop = frames[round(value * (len(frames) - 1))], 0
        elif c["kind"] == "fader":
            frame, drop = frames[0], (0.5 - (values or {}).get(c["id"], (0.50, 0.66, 0.42, 0.58, 0.74)[k % 5])) * c["travel"]
        else:
            frame, drop = frames[int(on) % len(frames)], 0
        over(image, premultiplied(frame), round(c["center"][0] - origin[0]), round(c["center"][1] - origin[1] + drop))
    return image, info


def on_wall(image, shade=(0.776, 0.776, 0.78)):
    return image[..., :3] + np.array(shade[::-1], np.float32) * (1 - image[..., 3:])


def save_png(path, image):
    cv2.imwrite(str(path), (np.clip(image, 0, 1) * 255 + 0.5).astype(np.uint8))


def save_webp(path, image, quality):
    """Premultiplied floats in BGRA order -> WebP with straight alpha."""
    alpha = image[..., 3:]
    rgb = np.where(alpha > 1e-4, image[..., :3] / np.maximum(alpha, 1e-4), 0)[..., ::-1]
    data = (np.clip(np.dstack([rgb, alpha]), 0, 1) * 255 + 0.5).astype(np.uint8)
    path.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(data, "RGBA").save(path, "WEBP", quality=quality, method=6, alpha_quality=90)


def sprites_for(keys):
    return sorted({c["sprite"] for key in keys for c in info_of(key)["controls"]})


def draft(keys):
    (WORK / "look").mkdir(parents=True, exist_ok=True)
    for key in keys:
        if not blender("render.py", "draft", key, WORK, 40):
            continue
        for sprite in sprites_for([key]):
            if not frames_of(sprite):
                blender("render.py", "sprite", sprite, WORK, 64, 3)
        save_png(WORK / "look" / f"{flat(key)}.png", on_wall(dressed(key)[0]))


def render(keys, again):
    """Final quality. Finished work is marked with an empty .final file and skipped, so that a run can
    be resumed; `again` renders it anew. Controls are only rendered when their mark is missing."""
    failed = []

    def fresh(name):
        return (WORK / f"{flat(name)}.final").exists() and not (again and name in keys)

    def finish(name, *args):
        if fresh(name):
            return
        if blender("render.py", *args):
            (WORK / f"{flat(name)}.final").touch()
        else:
            failed.append(name)

    for key in keys:
        finish(key, "object", key, WORK, SAMPLES)
    for sprite in sprites_for([k for k in keys if (WORK / f"{flat(k)}.json").exists()]):
        if not fresh(sprite):
            for old in frames_of(sprite):
                old.unlink()
        finish(sprite, "sprite", sprite, WORK, 128, FRAMES)
    print("failed:", failed or "nothing")


def strip(images, columns):
    """Packs equal cells into rows, first frame top left."""
    h, w = images[0].shape[:2]
    rows = math.ceil(len(images) / columns)
    out = np.zeros((rows * h, columns * w, 4), np.float32)
    for k, image in enumerate(images):
        y, x = divmod(k, columns)
        out[y * h:(y + 1) * h, x * w:(x + 1) * w] = image
    return out


def number(v):
    return f"{v:.1f}".rstrip("0").rstrip(".") if isinstance(v, float) else str(v)


def line(key, value):
    if isinstance(value, bool):
        return f"{key} = {str(value).lower()}"
    if isinstance(value, str):
        return f'{key} = "{value}"'
    if isinstance(value, (list, tuple)):
        return f"{key} = [{', '.join(number(v) for v in value)}]"
    return f"{key} = {number(value)}"


def pack(keys):
    """Turns the renders into the files the interface loads, and writes the manifest."""
    objects, sprites, wanted = [], {}, {}
    for key in keys:
        if not (WORK / f"{flat(key)}.final").exists():
            print("not rendered:", key)
            continue
        info, group, scale = info_of(key), key.split("/")[0], room_scale(key)
        close = lettering(body(key), info["labels"])
        small = shrink(body(key, stacked=group == "amp"), scale)
        if group == "cab":
            behind_plinth(small, info, scale)
        save_webp(ASSETS / f"{key}.webp", close, 80 if group == "cab" else 88)
        save_webp(ASSETS / f"{key}.room.webp", small, 86 if group == "cab" else 90)
        entry = dict(id=key, closeup=f"{key}.webp", room=f"{key}.room.webp", size=list(info["size"]),
                     room_size=[small.shape[1], small.shape[0]], body=info["body"],
                     floor_y=info["floor_y"], wall_y=info["wall_y"])
        for extra in ("stand_y", "screen"):
            if extra in info:
                entry[extra] = info[extra]
        controls = []
        for c in info["controls"]:
            place = "amp" if group == "amp" else "pedal"
            controls.append(dict(id=c["id"], kind=c["kind"], sprite=f"{c['sprite']}@{place}", center=c["center"], travel=c["travel"]))
            wanted.setdefault(c["sprite"], set()).add(place)
        if "lit" in info:                       # the part of the object that glows is its lamp
            left, top, right, bottom = info["lit"]
            glow = premultiplied(WORK / f"{flat(key)}.lit.png")[:bottom - top, :right - left]
            sprite = f"{key}.lamp"
            save_webp(ASSETS / f"{sprite}.webp", strip([np.zeros_like(glow), glow], 1), 88)
            tiny = shrink(glow, scale)
            save_webp(ASSETS / f"{sprite}.room.webp", strip([np.zeros_like(tiny), tiny], 1), 90)
            sprites[sprite] = dict(
                file=f"{sprite}.webp", frames=2, columns=1, cell=[glow.shape[1], glow.shape[0]],
                origin=[glow.shape[1] / 2, glow.shape[0] / 2],
                room=dict(file=f"{sprite}.room.webp", frames=2, columns=1, cell=[tiny.shape[1], tiny.shape[0]],
                          origin=[tiny.shape[1] / 2, tiny.shape[0] / 2]))
            controls.append(dict(id="lamp", kind="lamp", sprite=sprite, center=[(left + right) / 2, (top + bottom) / 2], travel=0))
        objects.append((entry, controls))
    for sprite, places in sorted(wanted.items()):
        if not (WORK / f"{flat(sprite)}.final").exists():
            print("only a draft:", sprite)
        info, images = info_of(sprite), [premultiplied(p) for p in frames_of(sprite)]
        columns = COLUMNS if len(images) > 2 else 1
        save_webp(ASSETS / f"{sprite}.webp", strip(images, columns), 88)
        few = images[::2] if len(images) == FRAMES else images
        for place in sorted(places):            # one id per scale, the large picture is the same file
            scale = room_scale(place + "/")
            tiny = [shrink(i, scale) for i in few]
            h, w = tiny[0].shape[:2]
            small = f"{sprite}.{place}.room.webp"
            save_webp(ASSETS / small, strip(tiny, columns), 90)
            ox, oy = (o * n / m for o, n, m in zip(info["origin"], (w, h), info["cell"]))
            sprites[f"{sprite}@{place}"] = dict(
                file=f"{sprite}.webp", frames=len(images), columns=columns, cell=list(info["cell"]), origin=info["origin"],
                room=dict(file=small, frames=len(few), columns=columns, cell=[w, h], origin=[round(ox, 2), round(oy, 2)]))
    text = ["# Written by art/build.py. Do not edit.", "version = 1", "scale = 2.0", "room_has_knobs = false", ""]
    for name, (_, junction, plinths) in SCENES.items():
        if not (WORK / f"{name}.png").exists():
            print("not rendered: scene", name)
            continue
        # A wall is one long gradient. In 8 bits it would show contour lines, each colour at another
        # place, so it is made neutral and dithered. Lossy WebP would undo that.
        grey = read(WORK / f"{name}.png")[..., :3] @ np.array([0.0722, 0.7152, 0.2126], np.float32)
        grain = np.random.default_rng(1).normal(0, 0.5, grey.shape)
        picture = np.clip(grey * 255 + grain + 0.5, 0, 255).astype(np.uint8)
        Image.fromarray(picture, "L").convert("RGB").save(ASSETS / f"{name}.webp", "WEBP", lossless=True, method=6)
        boxes = ", ".join(line("", list(plinth_box(p, junction)))[3:] for p in plinths)
        text += ["[[scene]]", line("id", name), line("file", f"{name}.webp"),
                 line("size", [picture.shape[1], picture.shape[0]]), line("wall_y", junction * 2), f"plinths = [{boxes}]", ""]
    for entry, controls in objects:
        text += ["[[object]]", *(line(k, v) for k, v in entry.items()), ""]
        for c in controls:
            text += ["[[object.control]]", *(line(k, v) for k, v in c.items()), ""]
    for sprite, entry in sorted(sprites.items()):
        room = entry.pop("room")
        text += ["[[sprite]]", line("id", sprite), *(line(k, v) for k, v in entry.items()),
                 "[sprite.room]", *(line(k, v) for k, v in room.items()), ""]
    used = {ASSETS / "manifest.toml"} | {ASSETS / f for f in re.findall(r'^(?:closeup|room|file) = "(.+)"$', "\n".join(text), re.M)}
    for old in sorted(set(p for p in ASSETS.rglob("*") if p.is_file()) - used):
        print("no longer used, delete by hand:", old.relative_to(ASSETS).as_posix())
    (ASSETS / "manifest.toml").write_text("\n".join(text), encoding="utf-8", newline="\n")
    total = sum(p.stat().st_size for p in ASSETS.rglob("*") if p.is_file())
    print(len(objects), "objects,", len(sprites), "sprites,", f"{total / 1e6:.2f} MB")


TILT, PLINTH = math.radians(10), 114
WINDOW, CABINET_Y = 1200, 669       # width of the window; where the interface puts the foot of a cabinet
# name: lights, where wall and floor meet, plinths as (left, right); logical pixels of a 1200 x 760 window
SCENES = {"room": ("base,label,left,amp,right", 644, ((48, 397), (803, 1152))), "close": ("base,close", 644, ())}


def plinth_box(plinth, junction):
    """Where a plinth is in the picture: x, y, width, height in pixels."""
    top = round((junction - PLINTH * math.cos(TILT) - 1) * 2)
    bottom = round((junction + 112 * math.sin(TILT)) * 2)
    return plinth[0] * 2, top, (plinth[1] - plinth[0]) * 2, bottom - top


def behind_plinth(image, info, scale):
    """The shadow of a cabinet falls on the wall, so it ends where the right plinth hides that wall.
    The cabinet stands in the middle of the window, its foot at CABINET_Y."""
    _, junction, plinths = SCENES["room"]
    left, top, _, height = plinth_box(plinths[1], junction)
    x, _, w, _ = info["body"]
    column = round((x + w / 2) * scale + left - WINDOW)
    row = round(info["floor_y"] * scale + top - CABINET_Y * 2)
    image[max(row, 0):max(row + height, 0), column:] = 0


def scenes():
    for name, (lights, junction, plinths) in SCENES.items():
        places = ",".join(f"{a}:{b}:{PLINTH}" for a, b in plinths) or "-"
        blender("room.py", WORK, 128, name, lights, places, junction)


class Shop:
    """Reads the packed files the way the interface does. Used to check them."""

    def __init__(self):
        data = tomllib.loads((ASSETS / "manifest.toml").read_text(encoding="utf-8"))
        self.objects = {o["id"]: o for o in data["object"]}
        self.sprites = {s["id"]: s for s in data["sprite"]}
        self.scenes = {s["id"]: s for s in data.get("scene", [])}
        self.cache = {}

    def image(self, file):
        if file not in self.cache:
            data = np.asarray(Image.open(ASSETS / file).convert("RGBA"), np.float32)[..., [2, 1, 0, 3]] / 255
            self.cache[file] = np.dstack([data[..., :3] * data[..., 3:], data[..., 3]])
        return self.cache[file].copy()

    def cell(self, sprite, position, room=False):
        """The picture of a control and the point of it that belongs on the centre. `position` is 0 to 1."""
        s = self.sprites[sprite]["room"] if room else self.sprites[sprite]
        y, x = divmod(round(position * (s["frames"] - 1)), s["columns"])
        w, h = s["cell"]
        return self.image(s["file"])[y * h:(y + 1) * h, x * w:(x + 1) * w], s["origin"]

    def draw(self, key, on=True, values=None, room=False):
        o = self.objects[key]
        image, scale = self.image(o["room" if room else "closeup"]), o["room_size"][0] / o["size"][0] if room else 1
        for k, c in enumerate(o.get("control", [])):
            value = float(on) if c["kind"] in ("power", "lamp") else (values or {}).get(c["id"], (0.62, 0.40, 0.55, 0.70, 0.35, 0.50)[k % 6])
            cell, (ox, oy) = self.cell(c["sprite"], value, room)
            drop = (0.5 - value) * c["travel"] if c["kind"] == "fader" else 0
            over(image, cell, round(c["center"][0] * scale - ox), round((c["center"][1] + drop) * scale - oy))
        return image


SHEET = [("amp", 5, 0.40), ("cab", 9, 0.30), ("drive", 8, 0.62), ("mod delay", 10, 0.50), ("reverb comp gate wah eq pitch tuner", 10, 0.50),
         ("mic", 3, 0.5), ("pickup", 13, 0.52)]


def sheet(file):
    """Every packed object at a glance, on the colour of the gallery wall."""
    shop, width, rows = Shop(), 4200, []
    font = ImageFont.truetype(str(FONT), 26)
    for groups, columns, scale in SHEET:
        keys = [k for g in groups.split() for k in shop.objects if k.split("/")[0] == g]
        for at in range(0, len(keys), columns):
            part = keys[at:at + columns]
            images = []
            for key in part:
                drawn, left = shop.draw(key), shop.objects[key]
                x, y, w, h = left["body"]
                images.append((shrink(drawn, scale), (x + w / 2) * scale, left["floor_y"] * scale))
            step = (width - 160) / columns
            base = max(i[2] for i in images) + 20
            strip_ = np.full((int(max(base - f + i.shape[0] for i, _, f in images)) + 50, width, 3), 0.776, np.float32)
            for k, (image, cx, floor) in enumerate(images):
                over(strip_, image, round(80 + step * (k + 0.5) - cx), round(base - floor))
            canvas = Image.fromarray((np.clip(strip_[..., ::-1], 0, 1) * 255 + 0.5).astype(np.uint8))
            pen = ImageDraw.Draw(canvas)
            for k, key in enumerate(part):
                pen.text((80 + step * (k + 0.5), canvas.height - 14), key.split("/")[1], font=font, fill=(40, 40, 42), anchor="ms")
            rows.append(np.asarray(canvas)[..., ::-1])
    cv2.imwrite(file, np.vstack(rows))


def main():
    command, *rest = sys.argv[1:] or ["help"]
    WORK.mkdir(parents=True, exist_ok=True)
    known = catalogue()
    keys = [k for k in known if not rest or k in rest or k.split("/")[0] in rest]
    if command == "draft":
        draft(keys)
    elif command == "render":
        render(keys, bool(rest))
    elif command == "room":
        scenes()
    elif command == "sheet":
        sheet(rest[0])
    elif command == "pack":
        pack(known)
    elif command == "list":
        print("\n".join(known))
    else:
        print(__doc__)


if __name__ == "__main__":
    main()
