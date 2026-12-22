"""One module per object group. OBJECTS maps "<group>/<id>" to the function that builds it.

A builder receives `on` (is the lamp lit) and returns a dict:
    body      (width, height, depth) of the object in logical pixels
    controls  list of (id, kind, sprite, x, y, z)
    lit       optional (x0, x1, z0, z1): the area that changes when the lamp is on; it becomes
              the object's own lamp sprite
    travel    optional: how far the faders of this object move
    hung      optional: True if the object hangs on the wall instead of standing on the floor
    shadows   optional: how much of the shadow of the controls is kept, 0 to 1. Dark letters below a knob need less of it
    stand     optional (y, z): where the front edge of an object on top of this one goes
    screen    optional (x0, x1, z0, z1, y): the area the interface draws into
"""
from . import amps, cabs, drives, effects, mics, pickups

OBJECTS = {**amps.OBJECTS, **cabs.OBJECTS, **drives.OBJECTS, **effects.OBJECTS, **mics.OBJECTS,
           **pickups.OBJECTS}
