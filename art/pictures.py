"""Turns the raw photographs of studio.py into the pictures the website loads:

    python art/pictures.py <raw folder> <out folder>
    python art/pictures.py <raw folder> <out folder> knobs <raw knobs folder>

Adds the bloom a lens gives to glowing glass, lets the edges run into the black of the page and
writes WebP in two sizes, amps in a third for the
row below them. The second form makes the sheets of knobs, one row per knob and one
column per position, and knobs.json with their places in the picture."""
import json
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

import cv2  # noqa: E402  reads 16 bits per channel


def load(path):
    img = cv2.imread(str(path), cv2.IMREAD_UNCHANGED)[:, :, :3][:, :, ::-1]
    return img.astype(np.float32) / (65535 if img.dtype == np.uint16 else 255)


def bloom(img, amount=0.5):
    lin = img ** 2.2
    hot = np.clip(lin - 0.45, 0, None) * np.clip((lin[..., :1] - lin[..., 2:]) * 3, 0.15, 1)
    w = img.shape[1]
    for share, sigma in ((0.5, w / 500), (0.35, w / 130), (0.25, w / 40)):
        lin = lin + amount * share * cv2.GaussianBlur(hot, (0, 0), sigma)
    return np.clip(lin, 0, 1) ** (1 / 2.2)


def edges(img, left=0.12, top=0.12, bottom=0.14):
    h, w = img.shape[:2]
    ramp = lambda n, part: np.clip(np.minimum(np.arange(n), np.arange(n)[::-1]) / max(1, n * part), 0, 1)  # noqa: E731
    smooth = lambda t: t * t * (3 - 2 * t)  # noqa: E731
    y = np.minimum(np.clip(np.arange(h) / (h * top), 0, 1), np.clip(np.arange(h)[::-1] / (h * bottom), 0, 1))
    return img * smooth(ramp(w, left))[None, :, None] * smooth(y)[:, None, None]


def finish(img):
    img = edges(bloom(img))
    return np.clip((img - 0.012) / 0.988, 0, 1)


def save(img, out, name, sizes=(("", 1.0), ("-s", 0.5)), quality=84):
    img = img + (np.random.default_rng(1).random(img.shape[:2])[..., None] - 0.5) / 255      # no bands in the dark
    pic = Image.fromarray((np.clip(img, 0, 1) * 255 + 0.5).astype(np.uint8))
    for suffix, part in sizes:
        size = (round(pic.width * part), round(pic.height * part))
        pic.resize(size, Image.LANCZOS).save(out / f"{name}{suffix}.webp", quality=quality, method=6)
    print(name, pic.size, (out / f"{name}.webp").stat().st_size // 1024, "KB")


def picture(file, out):
    small = (("-t", 0.2),) if file.stem.startswith("amp-") else ()
    save(finish(load(file)), out, file.stem, (("", 1.0), ("-s", 0.5), *small))


def sheet(file, raw, out):
    """The knobs are cut out of the finished picture, so that they fit it to the last grey."""
    info, amp = json.loads(file.read_text()), file.stem
    whole = load(raw / f"amp-{amp}.png")
    x0, y0, *_ = info["box"]
    frames = info["frames"]
    half = max(4, round(max(k["r"] for k in info["knobs"]) * 1.5))
    cells = np.zeros((len(info["knobs"]) * 2 * half, frames * 2 * half, 4), np.float32)
    y, x = np.mgrid[-half:half, -half:half] + 0.5
    for f in range(frames):
        strip = load(file.with_name(f"{amp}.{f:02d}.png"))
        full = whole.copy()
        full[y0:y0 + strip.shape[0], x0:x0 + strip.shape[1]] = strip
        full = finish(full)
        for i, k in enumerate(info["knobs"]):
            cx, cy = round(k["x"]), round(k["y"])
            soft = np.clip((k["r"] * 1.42 - np.hypot(x, y)) / (k["r"] * 0.14), 0, 1)
            cell = cells[i * 2 * half:(i + 1) * 2 * half, f * 2 * half:(f + 1) * 2 * half]
            cell[..., :3] = full[cy - half:cy + half, cx - half:cx + half]
            cell[..., 3] = soft
    Image.fromarray((cells * 255 + 0.5).astype(np.uint8), "RGBA").save(out / f"knobs-{amp}.webp", quality=72, method=6)
    w, h = info["size"]
    print("knobs", amp, cells.shape, (out / f"knobs-{amp}.webp").stat().st_size // 1024, "KB")
    return amp, dict(frames=frames, sweep=info["sweep"], cell=[2 * half / w, 2 * half / h],
                     knobs=[dict(id=k["id"], x=round(k["x"]) / w, y=round(k["y"]) / h, r=k["r"] / w) for k in info["knobs"]])


def main():
    raw, out = map(Path, sys.argv[1:3])
    out.mkdir(parents=True, exist_ok=True)
    with ProcessPoolExecutor(5) as pool:
        if len(sys.argv) > 3:
            jobs = [pool.submit(sheet, f, raw, out) for f in sorted(Path(sys.argv[4]).glob("*.json"))]
            (out / "knobs.json").write_text(json.dumps(dict(j.result() for j in jobs)))
        else:
            for job in [pool.submit(picture, f, out) for f in sorted(raw.glob("*.png"))]:
                job.result()


if __name__ == "__main__":
    main()
