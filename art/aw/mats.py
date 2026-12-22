"""Materials. All procedural; colours are linear RGB."""
import math

import bpy

from . import textures
from .stage import U


class Shader:
    """A principled material with short names for wiring nodes."""

    def __init__(self, name, color=(0.5, 0.5, 0.5), rough=0.5, metal=0.0, **more):
        self.mat = bpy.data.materials.new(name)
        self.mat.use_nodes = True
        self.tree = self.mat.node_tree
        self.bsdf = next(n for n in self.tree.nodes if n.type == "BSDF_PRINCIPLED")
        self.out = next(n for n in self.tree.nodes if n.type == "OUTPUT_MATERIAL")
        self.set("Base Color", (*color, 1))
        self.set("Roughness", rough)
        self.set("Metallic", metal)
        for key, value in more.items():
            self.set(key.replace("_", " "), value)

    def set(self, name, value):
        target = self.bsdf.inputs[name]
        if hasattr(value, "is_output"):
            self.tree.links.new(value, target)
        else:
            target.default_value = value

    def node(self, kind, inputs=None, **props):
        n = self.tree.nodes.new(kind)
        for key, value in props.items():
            setattr(n, key, value)
        for key, value in (inputs or {}).items():
            if hasattr(value, "is_output"):
                self.tree.links.new(value, n.inputs[key])
            else:
                n.inputs[key].default_value = value
        return n

    def coords(self, scale=(1, 1, 1), space="Object", offset=(0, 0, 0)):
        c = self.node("ShaderNodeTexCoord")
        m = self.node("ShaderNodeMapping", {"Vector": c.outputs[space], "Scale": scale, "Location": offset})
        return m.outputs[0]

    def noise(self, vector, scale=1.0, detail=2.0, rough=0.5, distortion=0.0):
        return self.node("ShaderNodeTexNoise", {"Vector": vector, "Scale": scale, "Detail": detail,
                                                "Roughness": rough, "Distortion": distortion}).outputs["Fac"]

    def span(self, value, a, b, c, d, smooth=False):
        n = self.node("ShaderNodeMapRange", {"Value": value, "From Min": a, "From Max": b, "To Min": c, "To Max": d})
        if smooth:
            n.interpolation_type = "SMOOTHSTEP"
        return n.outputs[0]

    def math(self, op, a, b=0.0, clamp=False):
        n = self.node("ShaderNodeMath", {0: a, 1: b}, operation=op)
        n.use_clamp = clamp
        return n.outputs[0]

    def mix(self, fac, a, b, blend="MIX"):
        n = self.node("ShaderNodeMix", data_type="RGBA", blend_type=blend)
        for ident, value in (("Factor_Float", fac), ("A_Color", a), ("B_Color", b)):
            socket = next(s for s in n.inputs if s.identifier == ident)
            if hasattr(value, "is_output"):
                self.tree.links.new(value, socket)
            else:
                socket.default_value = (*value, 1) if isinstance(value, tuple) and len(value) == 3 else value
        return next(s for s in n.outputs if s.identifier == "Result_Color")

    def attribute(self, name):
        return self.node("ShaderNodeAttribute", attribute_name=name).outputs["Fac"]

    def bump(self, height, distance, strength=1.0, normal=None):
        inputs = {"Height": height, "Distance": distance * U, "Strength": strength}
        if normal is not None:
            inputs["Normal"] = normal
        return self.node("ShaderNodeBump", inputs).outputs[0]


_made = {}


def shared(build):
    """Every material exists once per scene."""
    def get(*args):
        key = (build.__name__, args)
        if key not in _made:
            _made[key] = build(*args)
        return _made[key]
    return get


def forget():
    _made.clear()


@shared
def ash(tone="black"):
    """Open-pored ash. `black` is stained, the grain stays visible where the light rakes."""
    dark, light, rough = {
        "black": ((0.0060, 0.0057, 0.0054), (0.028, 0.0262, 0.0243), 0.42),
        "pale": ((0.36, 0.25, 0.15), (0.56, 0.43, 0.29), 0.45),
        "walnut": ((0.055, 0.026, 0.013), (0.17, 0.088, 0.045), 0.40),
        "spruce": ((0.50, 0.34, 0.17), (0.66, 0.49, 0.28), 0.38),
    }[tone]
    s = Shader(f"ash-{tone}", rough=rough)
    info = s.node("ShaderNodeObjectInfo")
    shift = s.node("ShaderNodeCombineXYZ", {"X": s.math("MULTIPLY", info.outputs["Random"], 37.0),
                                            "Z": s.math("MULTIPLY", info.outputs["Random"], 11.0)}).outputs[0]
    base = s.node("ShaderNodeTexCoord").outputs["Object"]
    moved = s.node("ShaderNodeVectorMath", {0: base, 1: shift}, operation="ADD").outputs[0]
    # Tops are seen at a grazing angle; the smaller scale in depth keeps their grain legible.
    # Year rings: slow bands along the board, bent by an even slower noise.
    wide = s.node("ShaderNodeMapping", {"Vector": moved, "Scale": (0.13, 0.30, 1.0)}).outputs[0]
    rings = s.noise(wide, 1.7, 2, 0.45, 0.25)
    bands = s.math("PINGPONG", s.math("MULTIPLY", rings, 9.0), 0.5)
    # Pores: short dark strokes.
    fine = s.node("ShaderNodeMapping", {"Vector": moved, "Scale": (0.55, 4.5, 17)}).outputs[0]
    pores = s.span(s.noise(fine, 2.6, 3, 0.62), 0.50, 0.66, 0, 1, True)
    pores = s.math("MULTIPLY", pores, s.span(bands, 0.05, 0.4, 1.0, 0.35))
    tint = s.math("SUBTRACT", s.span(bands, 0, 0.5, 0.95, 0.35), s.math("MULTIPLY", pores, 0.75), clamp=True)
    s.set("Base Color", s.mix(tint, dark, light))
    s.set("Roughness", s.span(pores, 0, 1, rough - 0.04, rough + 0.25))
    s.set("Specular IOR Level", 0.45)
    s.set("Normal", s.bump(s.math("MULTIPLY", pores, -1.0), 0.6, 0.4))
    return s.mat


@shared
def brushed(name, color, rough=0.30, aniso=0.55, along="X", grain=1.0):
    """Brushed metal sheet, brush lines horizontal (`along` X) or spun around the y axis (`spun`)."""
    s = Shader(f"brushed-{name}-{along}", color, rough, 1.0)
    s.set("Anisotropic", aniso)
    s.set("Anisotropic Rotation", 0.25)              # rough across the brush lines, smooth along them
    if along == "spun":
        s.set("Tangent", s.node("ShaderNodeTangent", direction_type="RADIAL", axis="Y").outputs[0])
        c = s.node("ShaderNodeSeparateXYZ", {0: s.coords()})
        radius = s.math("SQRT", s.math("ADD", s.math("MULTIPLY", c.outputs["X"], c.outputs["X"]),
                                       s.math("MULTIPLY", c.outputs["Z"], c.outputs["Z"])))
        line = s.node("ShaderNodeTexNoise", {"W": s.math("MULTIPLY", radius, 60.0), "Detail": 3.0},
                      noise_dimensions="1D").outputs["Fac"]
    else:
        s.set("Tangent", s.node("ShaderNodeTangent", direction_type="RADIAL", axis="Z").outputs[0])
        up = s.node("ShaderNodeSeparateXYZ", {0: s.node("ShaderNodeNewGeometry").outputs["True Normal"]}).outputs["Z"]
        s.set("Anisotropic", s.span(up, 0.5, 0.9, aniso, 0.0))      # on a top the radial tangent would draw a star
        line = s.noise(s.coords((0.35, 60, 60)), 2.0, 4, 0.6)
    s.set("Roughness", s.span(line, 0.3, 0.7, rough - 0.06 * grain, rough + 0.08 * grain))
    dark = tuple(c * (1 - 0.16 * grain) for c in color)
    s.set("Base Color", s.mix(s.span(line, 0.3, 0.7, 0, 1), dark, color))
    s.set("Normal", s.bump(line, 0.12 * grain, 0.35))
    return s.mat


BRASS = (0.72, 0.44, 0.155)
STEEL = (0.56, 0.565, 0.57)


@shared
def metal(name, color, rough=0.2):
    return Shader(f"metal-{name}", color, rough, 1.0).mat


@shared
def anodised(along="spun"):
    """Black anodised aluminium: metal under a thin dark skin."""
    s = Shader(f"anodised-{along}", (0.105, 0.105, 0.110), 0.5, 1.0)
    s.set("Anisotropic", 0.85)
    s.set("Anisotropic Rotation", 0.25)
    s.set("Tangent", s.node("ShaderNodeTangent", direction_type="RADIAL", axis="Y").outputs[0])
    c = s.node("ShaderNodeSeparateXYZ", {0: s.coords()})
    radius = s.math("SQRT", s.math("ADD", s.math("MULTIPLY", c.outputs["X"], c.outputs["X"]),
                                   s.math("MULTIPLY", c.outputs["Z"], c.outputs["Z"])))
    line = s.node("ShaderNodeTexNoise", {"W": s.math("MULTIPLY", radius, 90.0), "Detail": 2.0},
                  noise_dimensions="1D").outputs["Fac"]
    s.set("Roughness", s.span(line, 0.3, 0.7, 0.46, 0.56))
    s.set("Normal", s.bump(line, 0.10, 0.35))
    return s.mat


@shared
def plain(name, color, rough=0.6, spec=0.5):
    s = Shader(name, color, rough)
    s.set("Specular IOR Level", spec)
    return s.mat


@shared
def powder(name, color, rough=0.5):
    """Powder coat: an even colour with the faint orange-peel of a baked finish."""
    s = Shader(f"powder-{name}", color, rough)
    s.set("Normal", s.bump(s.noise(s.coords(), 38, 2, 0.5), 0.35, 0.25))
    return s.mat


@shared
def ink(name="ivory"):
    color = {"ivory": (0.88, 0.84, 0.75), "black": (0.012, 0.011, 0.010)}[name]
    s = Shader(f"ink-{name}", color, 0.55)
    s.set("Specular IOR Level", 0.2)
    if name == "ivory":                      # lettering stays readable in the shadow of a knob
        s.set("Emission Color", (*color, 1))
        s.set("Emission Strength", 0.22)
    return s.mat


@shared
def glow(color, strength):
    s = Shader(f"glow-{strength}", (0.02, 0.01, 0.005), 0.6)
    s.set("Emission Color", (*color, 1))
    s.set("Emission Strength", strength)
    return s.mat


@shared
def clear(name="acrylic", tint=(1, 1, 1), reflect=1.0, rough=0.0):
    """Thin clear sheet or bulb: straight through, plus the Fresnel reflection of the surface.

    No refraction, hence no caustics and no noise; light and shadow rays pass."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    s = Shader.__new__(Shader)
    s.mat, s.tree = mat, mat.node_tree
    s.tree.nodes.clear()
    s.bsdf = None
    s.out = s.tree.nodes.new("ShaderNodeOutputMaterial")
    through = s.node("ShaderNodeBsdfTransparent", {"Color": (*tint, 1)})
    gloss = s.node("ShaderNodeBsdfAnisotropic", {"Color": (1, 1, 1, 1), "Roughness": rough})
    fresnel = s.node("ShaderNodeFresnel", {"IOR": 1.49}).outputs[0]
    path = s.node("ShaderNodeLightPath")
    fac = s.math("MULTIPLY", s.math("MULTIPLY", fresnel, reflect, clamp=True),
                 s.math("SUBTRACT", 1.0, path.outputs["Is Shadow Ray"]))
    mix = s.node("ShaderNodeMixShader", {0: fac, 1: through.outputs[0], 2: gloss.outputs[0]})
    s.tree.links.new(mix.outputs[0], s.out.inputs["Surface"])
    return mat


@shared
def glaze(name, deep, mid, pale):
    """Ceramic glaze: runs thin over edges, where the pale body shows, and pools below and in hollows."""
    s = Shader(f"glaze-{name}", mid, 0.35)
    cloud = s.noise(s.coords((1, 1, 0.6)), 0.55, 1, 0.4)
    height = s.node("ShaderNodeSeparateXYZ", {0: s.node("ShaderNodeTexCoord").outputs["Object"]}).outputs["Z"]
    run = s.math("ADD", s.span(height, 0.0, 4.9, 0.0, 1.0), s.math("MULTIPLY", s.math("SUBTRACT", cloud, 0.5), 0.5))
    body = s.mix(s.span(run, 0.05, 1.0, 0, 1, True), deep, mid)
    # A few iron specks from the clay.
    cells = s.node("ShaderNodeTexVoronoi", {"Vector": s.coords(), "Scale": 11.0})
    pick = s.node("ShaderNodeSeparateColor", {0: cells.outputs["Color"]}).outputs[0]
    dot = s.math("MULTIPLY", s.span(cells.outputs["Distance"], 0.05, 0.10, 1, 0, True), s.span(pick, 0.80, 0.82, 0, 0.55))
    body = s.mix(dot, body, tuple(c * 0.25 for c in deep))
    pooled = s.mix(s.span(s.attribute("dent"), 0, 16, 0, 0.55), body, tuple(c * 0.6 for c in deep))
    ragged = s.noise(s.coords(), 6, 3, 0.6)
    thin = s.math("ADD", s.attribute("edge"), s.math("MULTIPLY", s.math("SUBTRACT", ragged, 0.5), 0.35))
    s.set("Base Color", s.mix(s.span(thin, 0.45, 1.0, 0, 0.8, True), pooled, pale))
    s.set("Specular IOR Level", 0.2)
    s.set("Coat Weight", 1.0)
    s.set("Coat Roughness", 0.045)
    s.set("Coat IOR", 1.5)
    s.set("Coat Normal", s.bump(s.noise(s.coords((1, 1, 0.7)), 1.1, 1, 0.3), 5.0, 0.12))
    return s.mat


@shared
def cloth(name, width, height, pitch, warp, weft, seed, holes=()):
    """Woven cloth. The weave is computed thread by thread (textures.weave)."""
    color, relief = textures.weave_images(name, width, height, pitch, warp, weft, seed)
    s = Shader(f"cloth-{name}", rough=0.85)
    uv = s.node("ShaderNodeTexCoord").outputs["UV"]
    tint = s.node("ShaderNodeTexImage", {"Vector": uv}, image=color, interpolation="Cubic")
    high = s.node("ShaderNodeTexImage", {"Vector": uv}, image=relief, interpolation="Cubic")
    s.set("Base Color", tint.outputs["Color"])
    s.set("Alpha", tint.outputs["Alpha"])
    s.set("Specular IOR Level", 0.15)
    s.set("Sheen Weight", 0.12)
    s.set("Sheen Roughness", 0.5)
    s.set("Sheen Tint", (*(min(1.0, c * 6) for c in warp[1]), 1))
    s.set("Normal", s.bump(high.outputs["Color"], pitch * 0.35, 0.8))
    return s.mat


@shared
def lacquer(name, color, rough=0.30, coat=1.0):
    """Sprayed and polished paint: a colour coat under clear lacquer."""
    s = Shader(f"lacquer-{name}", color, rough)
    s.set("Specular IOR Level", 0.25)
    # Tops are seen at a grazing angle, where lacquer is a plain mirror. Holding that back keeps the colour.
    up = s.node("ShaderNodeSeparateXYZ", {0: s.node("ShaderNodeNewGeometry").outputs["True Normal"]}).outputs["Z"]
    s.set("Coat Weight", s.span(up, 0.4, 0.95, coat, coat * 0.25))
    s.set("Coat Roughness", 0.05)
    s.set("Coat Normal", s.bump(s.noise(s.coords(), 2.2, 1, 0.3), 1.5, 0.06))
    return s.mat


@shared
def corten():
    """Weathering steel: a tight, dry layer of rust with darker clouds and runs."""
    s = Shader("corten", rough=0.82)
    cloud = s.noise(s.coords(), 0.8, 6, 0.68)
    speck = s.noise(s.coords(), 22, 5, 0.75)
    pits = s.node("ShaderNodeTexVoronoi", {"Vector": s.coords(), "Scale": 26.0}).outputs["Distance"]
    fac = s.math("ADD", s.math("MULTIPLY", cloud, 0.45), s.math("MULTIPLY", speck, 0.55))
    rust = s.mix(s.span(fac, 0.38, 0.62, 0, 1, True), (0.050, 0.020, 0.013), (0.185, 0.062, 0.026))
    s.set("Base Color", s.mix(s.span(pits, 0.10, 0.24, 0.55, 0, True), rust, (0.030, 0.014, 0.010)))
    s.set("Specular IOR Level", 0.2)
    s.set("Normal", s.bump(s.math("ADD", speck, s.math("MULTIPLY", pits, 0.8)), 1.6, 0.5))
    return s.mat


@shared
def stone(name, light, dark, rough=0.75, scale=1.0):
    """Cast stone, plaster or concrete: soft clouds, fine grain, a few air holes."""
    s = Shader(f"stone-{name}", light, rough)
    cloud = s.noise(s.coords(), 1.2 * scale, 4, 0.55)
    grain = s.noise(s.coords(), 40, 3, 0.7)
    tone = s.math("ADD", s.math("MULTIPLY", cloud, 0.7), s.math("MULTIPLY", grain, 0.3))
    cells = s.node("ShaderNodeTexVoronoi", {"Vector": s.coords(), "Scale": 9.0})
    pick = s.node("ShaderNodeSeparateColor", {0: cells.outputs["Color"]}).outputs[0]
    hole = s.math("MULTIPLY", s.span(cells.outputs["Distance"], 0.04, 0.085, 1, 0, True), s.span(pick, 0.86, 0.87, 0, 1))
    s.set("Base Color", s.mix(hole, s.mix(s.span(tone, 0.35, 0.65, 0, 1, True), dark, light), tuple(c * 0.45 for c in dark)))
    s.set("Specular IOR Level", 0.25)
    s.set("Normal", s.bump(s.math("SUBTRACT", s.math("MULTIPLY", grain, 0.25), hole), 0.9, 0.5))
    return s.mat


@shared
def felt(name, color):
    s = Shader(f"felt-{name}", color, 0.95)
    fibre = s.noise(s.coords((1, 1, 1)), 26, 5, 0.75, 1.4)
    s.set("Base Color", s.mix(s.span(fibre, 0.35, 0.65, 0, 1), tuple(c * 0.72 for c in color), color))
    s.set("Specular IOR Level", 0.1)
    s.set("Sheen Weight", 0.35)
    s.set("Sheen Roughness", 0.45)
    s.set("Sheen Tint", (*(min(1.0, c * 2.5 + 0.05) for c in color), 1))
    s.set("Normal", s.bump(fibre, 1.6, 0.5))
    return s.mat


@shared
def cast(name, tint, depth=60.0, rough=0.03):
    """Cast coloured acrylic, solid: real refraction, colour that deepens with thickness."""
    s = Shader(f"cast-{name}", (1, 1, 1), rough)
    s.set("Transmission Weight", 1.0)
    s.set("IOR", 1.3)
    absorb = s.node("ShaderNodeVolumeAbsorption", {"Color": (*tint, 1), "Density": 1 / (depth * U)})
    s.tree.links.new(absorb.outputs[0], s.out.inputs["Volume"])
    return s.mat


@shared
def perforated(name, color, pitch, hole, rough=0.35, metal=1.0, discs=()):
    """Sheet with round holes in a staggered grid, cut by transparency. With `discs` (x, z, radius)
    there are holes only inside those circles. Coordinates are the object's own."""
    s = Shader(f"perforated-{name}", color, rough, metal)
    c = s.node("ShaderNodeSeparateXYZ", {0: s.node("ShaderNodeTexCoord").outputs["Object"]})
    x, z = (s.math("DIVIDE", c.outputs[a], pitch * U) for a in ("X", "Z"))
    row = s.math("DIVIDE", z, math.sqrt(0.75))
    odd = s.math("MULTIPLY", s.math("FLOORED_MODULO", s.math("FLOOR", row), 2.0), 0.5)
    fx = s.math("SUBTRACT", s.math("FRACT", s.math("ADD", x, odd)), 0.5)
    fz = s.math("MULTIPLY", s.math("SUBTRACT", s.math("FRACT", row), 0.5), math.sqrt(0.75))
    dist = s.math("SQRT", s.math("ADD", s.math("MULTIPLY", fx, fx), s.math("MULTIPLY", fz, fz)))
    solid = s.span(dist, hole / pitch / 2 - 0.03, hole / pitch / 2 + 0.03, 0, 1)
    if discs:
        outside = None                         # judged at the centre of a hole, so that none is cut in half
        hx = s.math("MULTIPLY", s.math("SUBTRACT", x, fx), pitch * U)
        hz = s.math("SUBTRACT", c.outputs["Z"], s.math("MULTIPLY", fz, pitch * U))
        for dx, dz, r in discs:
            a, b = s.math("SUBTRACT", hx, dx * U), s.math("SUBTRACT", hz, dz * U)
            far = s.math("GREATER_THAN", s.math("SQRT", s.math("ADD", s.math("MULTIPLY", a, a), s.math("MULTIPLY", b, b))), r * U)
            outside = far if outside is None else s.math("MULTIPLY", outside, far)
        solid = s.math("MAXIMUM", solid, outside)
    s.set("Alpha", solid)
    s.set("Normal", s.bump(s.span(dist, hole / pitch / 2, hole / pitch / 2 + 0.07, 0, 1), 0.8, 0.5))
    return s.mat
