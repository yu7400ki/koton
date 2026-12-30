# /// script
# requires-python = ">=3.11"
# dependencies = ["fonttools==4.60.1"]
# ///
"""Draws the logo.

`svg` writes the images of `assets/logo`. It takes `IBMPlexSansJP-Bold.ttf`,
version 1.001, of https://github.com/IBM/plex for the letters.

`android` writes the launcher icon of the sample.

`assets/logo/README.md` describes the shape.
"""

import argparse
import cmath
import functools
import hashlib
import math
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

from fontTools.misc.transform import Transform
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parents[2]
IMAGES = ROOT / "assets" / "logo"
RESOURCES = ROOT / "android" / "sample" / "src" / "main" / "res"

FONT_DIGEST = "caaae63378895dcc12c4262cbb64d775274e1f159eeadbf74cde725e66682264"

NAVY = "#1d3b6b"
TEAL = "#2a9d9a"
PAPER = "#f3f1ec"
MINT = "#5dbbb7"

# Points are complex numbers, and y points down.
Curve = Callable[[float], complex]

# region: shape

# The side of the frame. The lengths of `Shape` have the same unit.
SIDE = 56.48


@dataclass(frozen=True)
class Shape:
    """The values of the drawing, which `assets/logo/README.md` explains."""

    upper_turn: float = -45
    lower_turn: float = -34
    stem: float = -0.255
    arm: float = -0.075
    grid: float = 63.28
    gap: float = 2.8
    corner: float = 1.4
    frame_corner: float = 3.2

    def point(self, u: float, v: float) -> complex:
        """Returns the place of the point (u, v) of the grid."""
        center = 0.05 + 0.1j
        x, y = u - center.real, v - center.imag
        x /= 1 - center.real if x > 0 else 1 + center.real
        y /= 1 - center.imag if y > 0 else 1 + center.imag
        distance = min(1, (abs(x) ** 2.5 + abs(y) ** 2.5) ** 0.4)
        blend = min(1, max(0, (y + 0.4) / 0.8))
        blend *= blend * (3 - 2 * blend)
        turn = self.upper_turn + (self.lower_turn - self.upper_turn) * blend
        turn = math.radians(turn) * (1 - distance**2) ** 1.5
        return (center + (complex(u, v) - center) * cmath.exp(1j * turn)) * self.grid / 2


def tangent(curve: Curve, t: float) -> complex:
    step = 1e-5
    direction = curve(t + step) - curve(t - step)
    return direction / abs(direction)


def parallel(curve: Curve, distance: float) -> Curve:
    """Returns the curve at `distance` to the right of `curve`, as seen on the way along it."""
    return lambda t: curve(t) + distance * 1j * tangent(curve, t)


def root(function: Callable[[float], float], low: float, high: float) -> float:
    rises = function(high) > 0
    for _ in range(60):
        middle = (low + high) / 2
        low, high = (low, middle) if (function(middle) > 0) == rises else (middle, high)
    return (low + high) / 2


def crossing(first: Curve, second: Curve, s: float, t: float) -> tuple[float, float]:
    """Returns the parameters at which the curves meet, near `s` and `t`."""
    step = 1e-5
    for _ in range(30):
        miss = second(t) - first(s)
        a = (first(s + step) - first(s - step)) / (2 * step)
        b = (second(t + step) - second(t - step)) / (2 * step)
        area = (a.conjugate() * b).imag
        s += (miss.conjugate() * b).imag / area
        t += (miss.conjugate() * a).imag / area
    return s, t


# endregion

# region: Bézier curves

# The largest distance between a curve and its Bézier curves.
TOLERANCE = 0.01


def bezier(points: tuple[complex, ...], t: float) -> complex:
    a, b, c, d = points
    s = 1 - t
    return s * s * s * a + 3 * s * s * t * b + 3 * s * t * t * c + t * t * t * d


def fit(curve: Curve, start: float, end: float) -> tuple[tuple[complex, ...], float]:
    """Returns the Bézier curve with the ends and the tangents of `curve`, and its error."""
    count = 40
    samples = [curve(start + (end - start) * i / count) for i in range(count + 1)]
    sign = 1 if end > start else -1
    first, last = sign * tangent(curve, start), -sign * tangent(curve, end)
    lengths = [0.0]
    for a, b in zip(samples, samples[1:]):
        lengths.append(lengths[-1] + abs(b - a))
    places = [length / lengths[-1] for length in lengths]
    a, d = samples[0], samples[-1]
    for _ in range(25):
        aa = ab = bb = ap = bp = 0.0
        for t, sample in zip(places, samples):
            s = 1 - t
            p, q = 3 * s * s * t * first, 3 * s * t * t * last
            rest = sample - (s * s * (s + 3 * t) * a + t * t * (t + 3 * s) * d)
            aa += abs(p) ** 2
            bb += abs(q) ** 2
            ab += (p.conjugate() * q).real
            ap += (p.conjugate() * rest).real
            bp += (q.conjugate() * rest).real
        area = aa * bb - ab * ab
        b = a + first * (ap * bb - bp * ab) / area
        c = d + last * (bp * aa - ap * ab) / area
        points = (a, b, c, d)
        for i in range(1, count):
            t, step = places[i], 1e-4
            slope = (bezier(points, t + step) - bezier(points, t - step)) / (2 * step)
            miss = samples[i] - bezier(points, t)
            places[i] = min(1, max(0, t + (miss * slope.conjugate()).real / abs(slope) ** 2))
    return points, max(abs(bezier(points, t) - sample) for t, sample in zip(places, samples))


def trace(curve: Curve, start: float, end: float) -> list[tuple[complex, ...]]:
    """Returns the fewest Bézier curves within the tolerance, with errors of the same size."""

    def split(tolerance: float) -> list[tuple[complex, ...]]:
        parts, place = [], start
        while place != end:
            stop = end
            if fit(curve, place, end)[1] > tolerance:
                low, high = place, end
                for _ in range(14):
                    middle = (low + high) / 2
                    if fit(curve, place, middle)[1] > tolerance:
                        high = middle
                    else:
                        low = middle
                stop = low
            parts.append(fit(curve, place, stop)[0])
            place = stop
        return parts

    parts, low, high = split(TOLERANCE), 0.0, TOLERANCE
    for _ in range(7):
        middle = (low + high) / 2
        shorter = split(middle) if middle > TOLERANCE / 50 else None
        if shorter and len(shorter) == len(parts):
            parts, high = shorter, middle
        else:
            low = middle
    return parts


# endregion

# region: outlines


@dataclass(frozen=True)
class Outline:
    """A closed outline of lines, arcs, and Bézier curves, clockwise."""

    start: complex
    # The radius of the arc or none, and the points after the last one.
    steps: list[tuple[float | None, tuple[complex, ...]]]

    def data(self, side: float, x: float, y: float) -> str:
        """Returns the path data with the frame of `side` at (x, y)."""
        scale = side / SIDE

        def number(value: float) -> str:
            return f"{value:.3f}".rstrip("0").rstrip(".").replace("-0.", "-.") or "0"

        def place(point: complex) -> str:
            point = (point + complex(SIDE, SIDE) / 2) * scale + complex(x, y)
            return f"{number(point.real)},{number(point.imag)}"

        data = f"M{place(self.start)}"
        for radius, points in self.steps:
            if radius is not None:
                size = number(radius * scale)
                data += f"A{size},{size} 0 0 1 {place(points[0])}"
            elif len(points) == 1:
                data += f"L{place(points[0])}"
            else:
                data += "C" + " ".join(place(point) for point in points)
        return data + "Z"


@functools.cache
def outlines(shape: Shape) -> tuple[Outline, Outline, Outline]:
    """Returns the stem, the upper arm, and the lower arm, with the center of the frame at 0."""
    half, corner, frame = SIDE / 2, shape.corner, shape.frame_corner
    near, far = shape.gap / 2, shape.gap / 2 + corner

    def stem(v: float) -> complex:
        return shape.point(shape.stem, v)

    def arm(u: float) -> complex:
        return shape.point(u, shape.arm)

    def line(*points: complex) -> list:
        return [(None, (point,)) for point in points]

    def along(curve: Curve, start: float, end: float) -> list:
        return [(None, part[1:]) for part in trace(curve, start, end)]

    # The centers of the arcs lie on the curves at `far`, and the arcs touch those at `near`.
    # The stem goes down, and the points to the right of it on its way have a smaller x.
    def mouth(side: int, end: int) -> float:
        center = parallel(stem, side * far)
        return root(lambda v: center(v).imag - end * (half - corner), end * 1.0, end * 0.5)

    def right_mouth(side: int) -> float:
        center = parallel(arm, side * far)
        return root(lambda u: center(u).real - (half - corner), 1.0, 0.5)

    top, bottom = mouth(1, -1), mouth(1, 1)
    left = parallel(stem, near)
    first = Outline(
        complex(-half + frame, -half),
        [
            *line(complex(parallel(stem, far)(top).real, -half)),
            (corner, (left(top),)),
            *along(left, top, bottom),
            (corner, (complex(parallel(stem, far)(bottom).real, half),)),
            *line(complex(-half + frame, half)),
            (frame, (complex(-half, half - frame),)),
            *line(complex(-half, -half + frame)),
            (frame, (complex(-half + frame, -half),)),
        ],
    )

    right = parallel(stem, -near)
    top, end = mouth(-1, -1), right_mouth(-1)
    edge = parallel(arm, -near)
    v, u = crossing(parallel(stem, -far), parallel(arm, -far), shape.arm - 0.2, shape.stem + 0.2)
    start = complex(parallel(stem, -far)(top).real, -half)
    second = Outline(
        start,
        [
            *line(complex(half - frame, -half)),
            (frame, (complex(half, -half + frame),)),
            *line(complex(half, parallel(arm, -far)(end).imag)),
            (corner, (edge(end),)),
            *along(edge, end, u),
            (corner, (right(v),)),
            *along(right, v, top),
            (corner, (start,)),
        ],
    )

    bottom, end = mouth(-1, 1), right_mouth(1)
    edge = parallel(arm, near)
    v, u = crossing(parallel(stem, -far), parallel(arm, far), shape.arm + 0.2, shape.stem + 0.2)
    third = Outline(
        edge(u),
        [
            *along(edge, u, end),
            (corner, (complex(half, parallel(arm, far)(end).imag),)),
            *line(complex(half, half - frame)),
            (frame, (complex(half - frame, half),)),
            *line(complex(parallel(stem, -far)(bottom).real, half)),
            (corner, (right(bottom),)),
            *along(right, bottom, v),
            (corner, (edge(u),)),
        ],
    )
    return first, second, third


# endregion

# region: images


def path(color: str, *data: str) -> str:
    return f'<path fill="{color}" d="{"".join(data)}"/>\n'


def mark(color: str, accent: str, side: float, x: float, y: float, shape: Shape = Shape()) -> str:
    """Returns the paths of the shape with the frame of `side` at (x, y)."""
    stem, upper, lower = (outline.data(side, x, y) for outline in outlines(shape))
    return path(color, stem, lower) + path(accent, upper)


def image(width: float, height: float, content: str) -> str:
    """Returns an SVG image of the size with `content`."""
    size = f'width="{width:g}" height="{height:g}" viewBox="0 0 {width:g} {height:g}"'
    start = f'<svg xmlns="http://www.w3.org/2000/svg" {size}>'
    return f"{start}\n<title>koton</title>\n{content}</svg>\n"


# The letters, and the kerning of the font after each in its units.
KERNING = [("k", -27), ("o", -6), ("t", -4), ("o", 0), ("n", 0)]


def letters(
    font: TTFont, size: float, spacing: float, x: float, middle: float
) -> tuple[str, float]:
    """Returns the path data of `koton` from `x` on, and its right end.

    The middle between the baseline and the top of the k is at `middle`.
    """
    glyphs, names = font.getGlyphSet(), font.getBestCmap()
    scale = size / font["head"].unitsPerEm
    outline = font["glyf"][names[ord("k")]]
    baseline = middle + outline.yMax * scale / 2
    pen = SVGPathPen(glyphs, lambda value: f"{value:.2f}".rstrip("0").rstrip("."))
    x -= outline.xMin * scale
    end = x
    for letter, kerning in KERNING:
        name = names[ord(letter)]
        glyphs[name].draw(TransformPen(pen, Transform(scale, 0, 0, -scale, x, baseline)))
        end = x + font["glyf"][name].xMax * scale
        x += (glyphs[name].width + kerning) * scale + spacing
    return pen.getCommands(), end


def logo(font: TTFont, color: str, accent: str, ink: str) -> str:
    """Returns the image of the shape with the name beside it."""
    data, end = letters(font, 44, -0.88, 63, 24)
    return image(math.ceil(end), 48, mark(color, accent, 48, 0, 0) + path(ink, data))


def write_images(font_path: Path) -> None:
    if hashlib.sha256(font_path.read_bytes()).hexdigest() != FONT_DIGEST:
        raise SystemExit(f"{font_path} is another version of the font")
    font = TTFont(font_path)
    background = f'<rect width="96" height="96" fill="{NAVY}"/>\n'
    images = {
        "logo.svg": logo(font, NAVY, TEAL, "#1f2328"),
        "logo-dark.svg": logo(font, PAPER, MINT, "#f0f6fc"),
        "icon.svg": image(96, 96, background + mark(PAPER, MINT, 68, 14, 14)),
    }
    for name, content in images.items():
        (IMAGES / name).write_text(content, "utf-8", newline="\n")


def vector(color: str, accent: str) -> str:
    """Returns a layer of the launcher icon, whose masks keep a circle of 66 dp."""
    stem, upper, lower = (outline.data(48, 30, 30) for outline in outlines(Shape()))
    paths = "".join(
        f'    <path\n        android:fillColor="{fill}"\n        android:pathData="{data}" />\n'
        for fill, data in ((color, stem), (accent, upper), (color, lower))
    )
    return (
        '<vector xmlns:android="http://schemas.android.com/apk/res/android"\n'
        '    android:width="108dp"\n    android:height="108dp"\n'
        f'    android:viewportWidth="108"\n    android:viewportHeight="108">\n{paths}</vector>\n'
    )


def write_resources() -> None:
    (RESOURCES / "drawable").mkdir(parents=True, exist_ok=True)
    layers = {"foreground": vector(PAPER, MINT), "monochrome": vector("#000000", "#000000")}
    for name, content in layers.items():
        (RESOURCES / "drawable" / f"launcher_{name}.xml").write_text(content, "utf-8", newline="\n")


# endregion


def main() -> None:
    parser = argparse.ArgumentParser(description="Draws the logo.")
    commands = parser.add_subparsers(dest="command", required=True)
    svg = commands.add_parser("svg", help="write the images of assets/logo")
    svg.add_argument("font", type=Path, help="the path of IBMPlexSansJP-Bold.ttf")
    commands.add_parser("android", help="write the launcher icon of the sample")
    arguments = parser.parse_args()
    if arguments.command == "svg":
        write_images(arguments.font)
    else:
        write_resources()


if __name__ == "__main__":
    main()
