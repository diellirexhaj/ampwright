"""Shapes. Lengths in logical pixels, see stage.py."""
import math

import bpy
import numpy as np
from mathutils import Matrix

from .stage import U, link


def mesh_object(name, verts, faces, mat=None, smooth=True, attributes=None):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([tuple(c * U for c in v) for v in verts], [], faces)
    for key, values in (attributes or {}).items():
        mesh.attributes.new(key, "FLOAT", "POINT").data.foreach_set("value", np.asarray(values, dtype=np.float32))
    if mat:
        mesh.materials.append(mat)
    if smooth:
        mesh.shade_smooth()
    mesh.update()
    return link(bpy.data.objects.new(name, mesh))


def weighted(obj):
    mod = obj.modifiers.new("normals", "WEIGHTED_NORMAL")
    mod.mode = "FACE_AREA"
    mod.weight = 100
    return obj


def bevel(obj, width, segments=4):
    mod = obj.modifiers.new("bevel", "BEVEL")
    mod.width = width * U
    mod.segments = segments
    mod.limit_method = "ANGLE"
    mod.angle_limit = math.radians(25)
    return weighted(obj)


def box(x0, x1, y0, y1, z0, z1, mat, r=1.5, segments=4, name="box"):
    cx, cy, cz = (x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2
    a, b, c = (x1 - x0) / 2, (y1 - y0) / 2, (z1 - z0) / 2
    verts = [(sx * a, sy * b, sz * c) for sx in (-1, 1) for sy in (-1, 1) for sz in (-1, 1)]
    faces = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    obj = mesh_object(name, verts, faces, mat)
    obj.location = (cx * U, cy * U, cz * U)
    if r:
        bevel(obj, r, segments)
    return obj


def frame(w, z0, z1, depth, t, mat, r=1.6, name="frame"):
    """Four boards with mitred corners. The grain of every board runs along its local x."""
    h = z1 - z0
    boards = []
    for length, offset, angle in ((w, h / 2, 0), (h, w / 2, 90), (w, h / 2, 180), (h, w / 2, 270)):
        a, b = length / 2, length / 2 - t
        section = [(-a, 0), (a, 0), (b, -t), (-b, -t)]           # x, z relative to the outer edge
        verts = [(x, y, z) for y in (0, depth) for x, z in section]
        faces = [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]
        obj = mesh_object(f"{name}{angle}", verts, faces, mat)
        turn = Matrix.Rotation(math.radians(angle), 4, "Y")
        obj.matrix_world = Matrix.Translation((0, 0, (z0 + z1) / 2 * U)) @ turn @ Matrix.Translation((0, 0, offset * U))
        obj.pass_index = angle
        boards.append(bevel(obj, r))
    return boards


def rounded(points, segments=6):
    """Turns (r, h[, radius]) corner points into a profile with real fillets."""
    out = []
    for i, p in enumerate(points):
        rad = p[2] if len(p) > 2 else 0
        if not rad or i in (0, len(points) - 1):
            out.append((p[0], p[1]))
            continue
        here = np.array(p[:2], float)
        a, b = np.array(points[i - 1][:2], float) - here, np.array(points[i + 1][:2], float) - here
        la, lb = np.linalg.norm(a), np.linalg.norm(b)
        a, b = a / la, b / lb
        half = math.acos(max(-1, min(1, float(a @ b)))) / 2
        cut = min(rad / math.tan(half), la * 0.49, lb * 0.49)
        rad = cut * math.tan(half)
        mid = (a + b) / np.linalg.norm(a + b)
        centre = here + mid * rad / math.sin(half)
        start, end = here + a * cut - centre, here + b * cut - centre
        angle = math.acos(max(-1, min(1, float(start @ end) / rad ** 2)))
        for k in range(segments + 1):
            t = k / segments
            s = (math.sin((1 - t) * angle) * start + math.sin(t * angle) * end) / math.sin(angle)
            out.append(tuple(centre + s))
    return out


def lathe(points, mat, axis="Z", segments=128, name="lathe", ripple=None, fillet=6):
    """Spins a profile of (r, h[, fillet radius]). Axis "Y" points at the viewer, "Z" up.

    `ripple(angle, r, h)` returns an offset of the radius, used for knurling."""
    profile = rounded(points, fillet)
    verts, faces = [], []
    n = len(profile)
    for s in range(segments):
        a = 2 * math.pi * s / segments
        for r, h in profile:
            rr = r + (ripple(a, r, h) if ripple else 0)
            x, y = rr * math.cos(a), rr * math.sin(a)
            verts.append((x, y, h) if axis == "Z" else (x, -h, y))
    for s in range(segments):
        t = (s + 1) % segments
        for i in range(n - 1):
            faces.append((s * n + i, t * n + i, t * n + i + 1, s * n + i + 1))
    obj = mesh_object(name, verts, faces, mat)
    # Close the poles without slivers and point every normal outwards.
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.shade_smooth()
    return weighted(obj)


def pebble(x0, x1, y0, y1, z0, z1, r, mat, dent=None, step=3, segments=10, name="pebble"):
    """A rounded box as one dense skin. `dent(x, z)` is how far the front is pushed in.

    Vertex attributes: `edge` runs from 0 on the flats to 1 in the middle of a rounding,
    `dent` holds the depth of the dent."""
    def ticks(a, b):
        ramp = [r * (1 - math.tan(math.radians(45 * (1 - k / segments)))) for k in range(segments)]
        inner = np.linspace(a + r, b - r, max(2, int((b - a - 2 * r) / step)))
        return np.array([a + t for t in ramp] + list(inner) + [b - t for t in reversed(ramp)])

    lo, hi = np.array([x0, y0, z0], float), np.array([x1, y1, z1], float)
    axes = [ticks(lo[k], hi[k]) for k in range(3)]
    verts, faces, base = [], [], 0
    for k in range(3):
        i, j = (k + 1) % 3, (k + 2) % 3
        gi, gj = np.meshgrid(axes[i], axes[j], indexing="ij")
        for side in (0, 1):
            p = np.zeros(gi.shape + (3,))
            p[..., i], p[..., j], p[..., k] = gi, gj, (lo, hi)[side][k]
            verts.append(p.reshape(-1, 3))
            a, b = gi.shape
            idx = base + np.arange(a * b).reshape(a, b)
            quad = np.stack([idx[:-1, :-1], idx[1:, :-1], idx[1:, 1:], idx[:-1, 1:]], -1).reshape(-1, 4)
            faces.append(quad if side else quad[:, ::-1])
            base += a * b
    p = np.concatenate(verts)
    core = np.clip(p, lo + r, hi - r)
    d = p - core
    normal = d / np.linalg.norm(d, axis=1, keepdims=True)
    p = core + normal * r
    edge = np.clip((1 - np.abs(normal).max(axis=1)) / (1 - math.sqrt(0.5)), 0, 1)
    depth = np.zeros(len(p))
    if dent:
        front = normal[:, 1] < -0.999
        depth[front] = dent(p[front, 0], p[front, 2])
        p[:, 1] += depth
    obj = mesh_object(name, p.tolist(), np.concatenate(faces).tolist(), mat, attributes={"edge": edge, "dent": depth})
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.shade_smooth()
    return weighted(obj)


def prism(outline, y0, y1, mat, r=1.5, segments=4, name="prism"):
    """Extrudes an outline of (x, z) corners, given counter-clockwise as seen from the front."""
    n = len(outline)
    verts = [(x, y0, z) for x, z in outline] + [(x, y1, z) for x, z in outline]
    faces = [tuple(range(n)), tuple(reversed(range(n, 2 * n)))]
    faces += [(i, i + n, (i + 1) % n + n, (i + 1) % n) for i in range(n)]
    obj = mesh_object(name, verts, faces, mat)
    if r:
        bevel(obj, r, segments)
    return obj


def arc(cx, cz, r, a0, a1, n=24):
    """Points on a circle from a0 to a1 degrees, 0 is right and 90 is up."""
    return [(cx + r * math.cos(math.radians(a0 + (a1 - a0) * k / n)), cz + r * math.sin(math.radians(a0 + (a1 - a0) * k / n)))
            for k in range(n + 1)]


def plate(x0, x1, z0, z1, r, n=16):
    """Outline of a rectangle with round corners."""
    return (arc(x1 - r, z0 + r, r, -90, 0, n) + arc(x1 - r, z1 - r, r, 0, 90, n)
            + arc(x0 + r, z1 - r, r, 90, 180, n) + arc(x0 + r, z0 + r, r, 180, 270, n))


def cut(obj, *tools):
    """Subtracts closed shapes. Runs before the bevel, so that the new edges are softened too."""
    for tool in tools:
        for mod in list(tool.modifiers):
            tool.modifiers.remove(mod)
        mod = obj.modifiers.new("cut", "BOOLEAN")
        mod.operation, mod.solver, mod.object = "DIFFERENCE", "EXACT", tool
        obj.modifiers.move(len(obj.modifiers) - 1, 0)
        tool.hide_render = True
        tool.visible_camera = False
    return obj


def wire(points, radius, mat, name="wire", closed=False, resolution=6):
    """A round wire or tube through (x, y, z) points."""
    curve = bpy.data.curves.new(name, "CURVE")
    curve.dimensions = "3D"
    curve.bevel_depth = radius * U
    curve.bevel_resolution = resolution
    curve.use_fill_caps = True
    line = curve.splines.new("POLY")
    line.points.add(len(points) - 1)
    for p, xyz in zip(line.points, points):
        p.co = (*(c * U for c in xyz), 1)
    line.use_cyclic_u = closed
    line.use_smooth = True
    curve.materials.append(mat)
    return link(bpy.data.objects.new(name, curve))


def group(objects, name, location=(0, 0, 0)):
    """Parents objects to an empty so that they move as one."""
    empty = link(bpy.data.objects.new(name, None))
    for obj in objects:
        obj.parent = empty
    empty.location = tuple(c * U for c in location)
    return empty
