"""How far two pictures' colour tones are apart, ignoring how bright they are."""
import numpy as np

CELL = 16          # pixels; small shifts between picture and model stay inside a cell
FILLED = 0.6       # share of a cell both pictures must cover
TO_XYZ = np.array([[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]])
WHITE = TO_XYZ.sum(1)


def tones(srgb):
    """The two colour axes of CIE Lab: green to red, and blue to yellow."""
    linear = np.where(srgb <= 0.04045, srgb / 12.92, ((srgb + 0.055) / 1.055) ** 2.4)
    xyz = linear @ TO_XYZ.T / WHITE
    f = np.where(xyz > 0.008856, np.cbrt(xyz), 7.787 * xyz + 16 / 116)
    return np.stack([500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], axis=-1)


def tone_distance(a, b, both):
    """Mean distance over cells, and that distance for each cell (nan where not covered)."""
    size = a.shape[0] // CELL
    weight = both[:size * CELL, :size * CELL].reshape(size, CELL, size, CELL).astype(float)
    count = weight.sum((1, 3))

    def averaged(rgb):
        cells = rgb[:size * CELL, :size * CELL, :3].reshape(size, CELL, size, CELL, 3)
        return (cells * weight[..., None]).sum((1, 3)) / np.maximum(count, 1)[..., None]

    apart = np.linalg.norm(tones(averaged(a)) - tones(averaged(b)), axis=-1)
    apart[count < FILLED * CELL * CELL] = np.nan
    return float(np.nanmean(apart)), apart
