"""Animated drawing properties. Endpoints are relative to the object's clip."""
from math import isfinite

# name, initial endpoints, supported limits
PROPERTIES = {
    "opacity": ("不透明度 (%)", (0, 100), (0, 100)),
    "x": ("横移動 (px)", (-100, 0), (-100000, 100000)),
    "y": ("縦移動 (px)", (60, 0), (-100000, 100000)),
    "scale": ("拡大率 (%)", (80, 100), (0, 1000)),
}


def read_animation(raw):
    result = {}
    if not isinstance(raw, dict):
        return result
    for key, pair in raw.items():
        if key not in PROPERTIES or not isinstance(pair, (list, tuple)) or len(pair) != 2:
            continue
        try:
            values = tuple(map(float, pair))
        except (ValueError, TypeError, OverflowError):
            continue
        low, high = PROPERTIES[key][2]
        if all(isfinite(v) and low <= v <= high for v in values):
            result[key] = values
    return result


def animation_value(animation, key, progress, default):
    if key not in animation:
        return default
    start, end = animation[key]
    return start + (end-start)*progress
