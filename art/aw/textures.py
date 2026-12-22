"""Pixel textures that shader nodes cannot draw well, computed with numpy."""
import bpy
import numpy as np


def _smooth_noise(rng, shape, cells):
    """Low-frequency noise in -1..1, `cells` control points per axis, cubic in between."""
    h, w = shape
    ch, cw = cells
    grid = rng.standard_normal((ch + 3, cw + 3))

    def basis(n, c):
        t = np.linspace(0, c, n, endpoint=False)
        i = t.astype(int)
        f = t - i
        k = np.stack([(1 - f) ** 3 / 6, (3 * f ** 3 - 6 * f ** 2 + 4) / 6,
                      (-3 * f ** 3 + 3 * f ** 2 + 3 * f + 1) / 6, f ** 3 / 6], -1)
        m = np.zeros((n, c + 3))
        for a in range(4):
            m[np.arange(n), i + a] += k[:, a]
        return m

    return np.clip(basis(h, ch) @ grid @ basis(w, cw).T, -1.5, 1.5)


def weave(width, height, pitch, warp, weft, seed):
    """Plain weave of melange yarn. Sizes in texture pixels; returns RGBA and height, bottom row first.

    Each yarn has its own shade and thickness, wanders a little and carries fibre streaks:
    that is what separates cloth from a checkerboard."""
    rng = np.random.default_rng(seed)
    y, x = np.mgrid[0:height, 0:width].astype(np.float32)
    wander = pitch * 0.16
    x = x + wander * _smooth_noise(rng, (height, width), (max(3, height // (pitch * 9)), max(3, width // (pitch * 3))))
    y = y + wander * _smooth_noise(rng, (height, width), (max(3, height // (pitch * 3)), max(3, width // (pitch * 9))))
    u, v = x / pitch, y / pitch
    i, j = np.floor(u).astype(int), np.floor(v).astype(int)
    fu, fv = u - i - 0.5, v - j - 0.5
    columns, rows = i.max() + 3, j.max() + 3
    thick_i = 0.90 + 0.10 * rng.standard_normal(columns).clip(-1.6, 1.6)
    thick_j = 0.90 + 0.10 * rng.standard_normal(rows).clip(-1.6, 1.6)

    def cross(f, thick):
        return np.sqrt(np.clip(1 - (2 * f / thick) ** 2, 0, 1))

    over = (i + j) % 2 == 0
    warp_h = cross(fu, thick_i[i]) * (0.55 + 0.45 * np.where(over, 1, -1) * np.cos(np.pi * fv))
    weft_h = cross(fv, thick_j[j]) * (0.55 + 0.45 * np.where(over, -1, 1) * np.cos(np.pi * fu))
    top = warp_h >= weft_h
    relief = np.maximum(warp_h, weft_h)

    def yarn(colors, index, along, across, count):
        """Melange: every yarn blends two shades in long streaks."""
        a, b = (np.asarray(c, np.float32) for c in colors)
        length = int(along.max() / pitch * 1.4) + 4
        streak = rng.random((count, 3, length)).astype(np.float32)
        lane = np.clip(((across + 0.5) * 3).astype(int), 0, 2)
        pos = np.maximum(along / pitch * 1.3, 0)
        k = np.minimum(pos.astype(int), length - 2)
        f = pos - k
        mixv = streak[index, lane, k] * (1 - f) + streak[index, lane, k + 1] * f
        shade = (1 + 0.13 * rng.standard_normal(count).clip(-2, 2))[index]
        return (a + (b - a) * mixv[..., None] ** 1.3) * shade[..., None]

    color = np.where(top[..., None], yarn(warp, i, y, fu, columns), yarn(weft, j, x, fv, rows))
    color = color * (0.35 + 0.65 * np.clip(relief, 0, 1))[..., None]
    alpha = np.clip(0.80 + 0.5 * relief, 0, 1) * np.clip(relief * 6, 0, 1)
    return np.dstack([np.clip(color, 0, 1), alpha]).astype(np.float32), np.clip(relief, 0, 1).astype(np.float32)


def weave_images(name, width, height, pitch, warp, weft, seed):
    """`width`, `height` and `pitch` in logical pixels; the texture has 4 texels per logical pixel."""
    k = 4
    rgba, relief = weave(int(width * k), int(height * k), int(pitch * k), warp, weft, seed)
    h, w = relief.shape

    def image(kind, data):
        img = bpy.data.images.new(f"{name}-{kind}", w, h, alpha=True, float_buffer=True)
        img.colorspace_settings.name = "Non-Color"       # the numbers are linear already
        img.alpha_mode = "CHANNEL_PACKED"
        img.pixels.foreach_set(data.astype(np.float32).ravel())
        img.update()
        img.pack()
        return img

    grey = np.dstack([relief, relief, relief, np.ones_like(relief)])
    return image("color", rgba), image("height", grey)
