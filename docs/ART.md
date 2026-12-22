# The pictures

Every amplifier, pedal, cabinet, microphone and pickup in Ampwright is a 3D model that exists only as Python code in
`art/`. Blender renders the models to images, and the window shows those images. There are no `.blend` files, no
downloaded models, textures or light maps, and no generated pictures.

## The design

All objects are meant to look as if one studio had made them for one exhibition: exact edges with a small bevel, a
line of shadow under everything, honest materials, and one idea per piece. The idea stands in the first line of each
function in `art/objects/`: a vitrine for seven valves, a slab of weathering steel sawn in two, a row of buckets that
are each a little less full than the one before. The modulation pedals are one series, with the movement of each effect
carved into the front. Objects are meant to be told apart by silhouette, colour and the arrangement of the knobs before
anyone reads a label. They hint at a family of sound and copy no product: no logos, scripts, panel layouts or signature
combinations of colour and shape. Light is the state: what is switched off is the same picture in half-dark, with its
lamp out.

## Rebuilding

Needed: Blender 5.2 and Python 3.11 or later with numpy, OpenCV and Pillow. A graphics card helps; without one Cycles
uses the processor.

```text
python art/build.py list                  all ids
python art/build.py draft amp/brit-800    a quick look at one object
python art/build.py render                final quality, everything that is not finished yet
python art/build.py render drive          the same for one group or some ids, even if finished
python art/build.py room                  the gallery itself
python art/build.py pack                  writes assets/ui and its manifest.toml
python art/build.py sheet all.png         one picture of all packed objects
```

Renders go to `$AMPWRIGHT_ART_WORK`, or to `ampwright-art` in the temporary folder. `build.py` runs one Blender at a
time and below normal priority. A stopped `render` continues where it was.
Everything together takes about an hour on a mid-range graphics card. `pack` writes to `$AMPWRIGHT_PICTURES` if that is
set; the interface can be built with the same variable, to look at new pictures before they belong to the project.

| file | what it does |
|---|---|
| `art/aw/stage.py` | camera, light, shadow catchers, render settings; the same for every object |
| `art/aw/geo.py`, `mats.py`, `textures.py` | shapes, materials, woven cloth |
| `art/aw/parts.py` | knobs, switches, lamps, valves |
| `art/objects/*.py` | the objects |
| `art/render.py` | one object or one control, runs in Blender |
| `art/room.py` | wall, floor and plinths, runs in Blender |
| `art/build.py` | starts Blender, separates shadows, prints labels, packs |

## How it fits together

- Lengths are logical pixels of the close-up; images have two pixels for each. The camera is orthographic and looks
  down by 10 degrees everywhere, so one picture of a knob fits every object.
- A body is rendered without its knobs, but with the shadows they throw. Knobs are film strips of 61 frames in which
  the light stays where it is while the knob turns.
- The shadow is part of the alpha channel. It is separated from the object with a second render, made lighter and
  faded out before the edge of the picture.
- Labels are printed on the finished close-up in Inter, so they stay sharp. The smaller pictures for the room have no
  labels, because they could not be read there.
- Every label is meant to have a contrast of at least 4.5 to 1. Where dark letters stand in the shadow of a knob, the
  object asks for less of that shadow (`shadows` in its function), and `pack` evens out what little is left.
- The two scenes are lossless and dithered, because a wall is one long gradient and would show bands otherwise.

## manifest.toml

Coordinates are pixels of the close-up image unless noted.

| entry | meaning |
|---|---|
| `scene` | the empty gallery: `room` with plinths, `close` without, for the close-up; `wall_y` is where wall and floor meet |
| `object.body` | x, y, width and height without the shadow |
| `object.floor_y` | the line the object stands on |
| `object.stand_y` | cabinets: the line on which an amplifier on top of it stands |
| `object.screen` | tuner: x, y, width and height of the glass the interface can draw into |
| `object.room`, `room_size` | the small picture; same proportions as the close-up |
| `control.center`, `travel` | where the control sits; how far a fader moves |
| `sprite` | film strip: `frames` in rows of `columns`; `origin` is the point of a cell that belongs on `center` |
| `sprite.room` | the same strip for the room view, with its own `file`, `frames`, `columns`, `cell` and `origin` |

A lamp has two frames, off and on. Where the glow of an object is its lamp, such as the valves of `amp/brit-plexi`, the
sprite covers that whole area and its first frame is empty.

## The typeface

Inter by The Inter Project Authors, version 4.001, SIL Open Font License 1.1. The files in `assets/fonts` are cut from
the font that Blender ships, with `art/fonts.py`, and contain the Latin characters only. The licence is next to them in
`OFL.txt`.
