"""blender -b --factory-startup --python-exit-code 1 -P tools/test_tones.py"""
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import tones

size = 64
everywhere = np.ones((size, size), dtype=bool)
teal = np.tile(np.array([0.15, 0.33, 0.40]), (size, size, 1))
navy = np.tile(np.array([0.16, 0.20, 0.36]), (size, size, 1))


def off(a, b, both=everywhere):
    return tones.tone_distance(a, b, both)[0]


assert off(teal, teal) == 0
assert abs(tones.tones(np.array([0.5, 0.5, 0.5]))).max() < 0.05, "grey must have no tone"
assert off(teal, navy) > 10, "teal and navy must count as clearly different"
assert off(teal, teal * 0.85) < 0.3 * off(teal, navy), "a darker teal is still teal"
half = everywhere.copy()
half[:, 32:] = False
mixed = teal.copy()
mixed[:, 32:] = navy[:, 32:]
assert off(mixed, teal, half) == 0, "pixels outside the shared area must not count"
print("TONES passed", round(off(teal, navy), 1), round(off(teal, teal * 0.85), 1))
