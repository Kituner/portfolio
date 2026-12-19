from bisect import bisect_right
from math import isfinite


def read_points(rows):
    by_time = {}
    for row in rows or ():
        try:
            t, x, y = map(float, row)
        except (ValueError, TypeError):
            continue
        if all(map(isfinite, (t, x, y))):
            by_time[t] = (t, x, y)
    return [by_time[t] for t in sorted(by_time)]


def handle_offset(points, index, side, handles=None):
    point = points[index]
    override = (handles or {}).get(point[0], {}).get(side)
    if override is not None:
        return override
    prev = points[max(0, index-1)]
    following = points[min(len(points)-1, index+1)]
    span = following[0] - prev[0]
    neighbor = prev if side == "in" else following
    factor = (neighbor[0] - point[0]) / (3 * span) if span else 0
    return tuple((following[k] - prev[k]) * factor for k in (1, 2))


def read_handles(raw, points):
    times = {p[0] for p in points}
    handles = {}
    if isinstance(raw, dict):
        for key, sides in raw.items():
            try:
                t = float(key)
            except (TypeError, ValueError):
                continue
            if t not in times or not isinstance(sides, dict):
                continue
            for side in ("in", "out"):
                try:
                    x, y = map(float, sides[side])
                except (KeyError, TypeError, ValueError):
                    continue
                if isfinite(x) and isfinite(y):
                    handles.setdefault(t, {})[side] = (x, y)
    return handles


def path_position(points, t, handles=None):
    i = bisect_right(points, t, key=lambda p: p[0])
    if i == 0 or i == len(points):
        return points[0 if i == 0 else -1][1:]
    a, b = points[i-1], points[i]
    u = (t-a[0]) / (b[0]-a[0])
    v = 1-u
    outgoing = handle_offset(points, i-1, "out", handles)
    incoming = handle_offset(points, i, "in", handles)
    return tuple(v**3*a[k+1] + 3*v*v*u*(a[k+1]+outgoing[k])
                 + 3*v*u*u*(b[k+1]+incoming[k]) + u**3*b[k+1] for k in (0, 1))
