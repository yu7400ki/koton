# /// script
# requires-python = ">=3.11"
# dependencies = ["fonttools==4.60.1"]
# ///
"""Draws the logo.

`svg` writes the images of `assets/logo`. It takes `IBMPlexSansJP-Bold.ttf`,
version 1.001, of https://github.com/IBM/plex for the letters.

`android` writes the launcher icons of the two sample apps.

`assets/logo/README.md` describes the shapes.
"""

import argparse
import cmath
import functools
import hashlib
import math
from collections.abc import Callable
from dataclasses import dataclass, replace
from pathlib import Path

from fontTools.misc.transform import Transform
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parents[2]
IMAGES = ROOT / "assets" / "logo"
SAMPLE = ROOT / "android" / "sample" / "src" / "main" / "res"
AOZORA = ROOT / "android" / "aozora" / "src" / "main" / "res"

FONT_DIGEST = "caaae63378895dcc12c4262cbb64d775274e1f159eeadbf74cde725e66682264"

NAVY = "#1d3b6b"
TEAL = "#2a9d9a"
PAPER = "#f3f1ec"
MINT = "#5dbbb7"

# Points are complex numbers, and y points down.
Curve = Callable[[float], complex]

# region: shapes

# A frame is a closed curve, clockwise, with its center at 0. The parameter starts at the
# top left and grows by 1 for each side. `start` is where the outline of the stem starts.


@dataclass(frozen=True)
class Square:
    """A square whose corners are arcs. `rim` leaves the arcs out."""

    side: float
    corner: float

    @property
    def start(self) -> float:
        return self.corner / self.side

    def rim(self, t: float) -> complex:
        side = math.floor(t)
        return complex((t - side - 0.5) * self.side, -self.side / 2) * 1j**side


@dataclass(frozen=True)
class Superellipse:
    """The curve |x|^exponent + |y|^exponent = (side / 2)^exponent, a circle for 2."""

    side: float
    exponent: float
    start: float = -0.5

    def rim(self, t: float) -> complex:
        direction = cmath.exp(1j * math.pi / 2 * (t - 1.5))
        power = abs(direction.real) ** self.exponent + abs(direction.imag) ** self.exponent
        return direction * self.side / 2 / power ** (1 / self.exponent)


@dataclass(frozen=True)
class Shape:
    """The values of the drawing, which `assets/logo/README.md` explains."""

    frame: Square | Superellipse
    grid: float
    gap: float
    corner: float
    stem: float
    arm: float
    shift: float = 0
    tilt: float = 0
    upper_turn: float = -45
    lower_turn: float = -34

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
        place = center + (complex(u, v) - center) * cmath.exp(1j * turn)
        return (place * self.grid / 2 + self.shift) * cmath.exp(1j * math.radians(self.tilt))


LOGO = Shape(Square(56.48, 3.2), grid=63.28, gap=2.8, corner=1.4, stem=-0.255, arm=-0.075)
ICON = Shape(
    Superellipse(54, 3), grid=60, gap=2.5, corner=1.8, stem=-0.275, arm=-0.075, shift=3, tilt=8
)
ROUND_ICON = replace(ICON, frame=Superellipse(55, 2))


def tangent(curve: Curve, t: float) -> complex:
    step = 1e-5
    direction = curve(t + step) - curve(t - step)
    return direction / abs(direction)


def parallel(curve: Curve, distance: float) -> Curve:
    """Returns the curve at `distance` to the right of `curve`, as seen on the way along it."""
    return lambda t: curve(t) + distance * 1j * tangent(curve, t)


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

    # The side of the frame that the outline is a part of.
    side: float
    start: complex
    # The radius of the arc or none, and the points after the last one.
    steps: list[tuple[float | None, tuple[complex, ...]]]

    def data(self, side: float, x: float, y: float) -> str:
        """Returns the path data with the frame of `side` at (x, y)."""
        scale = side / self.side

        def number(value: float) -> str:
            return f"{value:.3f}".rstrip("0").rstrip(".").replace("-0.", "-.") or "0"

        def place(point: complex) -> str:
            point = (point + complex(self.side, self.side) / 2) * scale + complex(x, y)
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


def along(curve: Curve, start: float, end: float) -> list:
    return [(None, part[1:]) for part in trace(curve, start, end)]


def around(frame: Square | Superellipse, start: float, end: float) -> list:
    """Returns the steps along the frame from the parameter `start` to `end`."""
    if isinstance(frame, Superellipse):
        return along(frame.rim, start, end)
    steps, size = [], frame.corner / frame.side
    for corner in range(math.ceil(start), math.floor(end) + 1):
        steps.append((None, (frame.rim(corner - size),)))
        steps.append((frame.corner, (frame.rim(corner + size),)))
    if end % 1 > size:
        steps.append((None, (frame.rim(end),)))
    return steps


@functools.cache
def outlines(shape: Shape) -> tuple[Outline, Outline, Outline]:
    """Returns the stem, the upper arm, and the lower arm, with the center of the frame at 0."""
    frame, corner = shape.frame, shape.corner
    near, far = shape.gap / 2, shape.gap / 2 + corner

    def stem(v: float) -> complex:
        return shape.point(shape.stem, v)

    def arm(u: float) -> complex:
        return shape.point(u, shape.arm)

    # The center of the arc between two curves lies on the parallels of both at the radius,
    # and the arc touches the curves at the parameters of its center.
    def mouth(line: Curve, side: int, place: float, rim: float) -> tuple[float, float]:
        return crossing(parallel(line, side * far), parallel(frame.rim, corner), place, rim)

    # The stem goes down, and the points to the right of it on its way have a smaller x.
    left, right = parallel(stem, near), parallel(stem, -near)
    upper, lower = parallel(arm, -near), parallel(arm, near)
    end = frame.start + 4

    v, t = mouth(stem, 1, -0.9, 0.3)
    w, b = mouth(stem, 1, 0.9, 2.7)
    first = Outline(
        frame.side,
        frame.rim(frame.start),
        [
            *around(frame, frame.start, t),
            (corner, (left(v),)),
            *along(left, v, w),
            (corner, (frame.rim(b),)),
            *around(frame, b, end),
        ],
    )

    v, t = mouth(stem, -1, -0.9, 0.4)
    u, r = mouth(arm, -1, 0.9, 1.4)
    w, x = crossing(parallel(stem, -far), parallel(arm, -far), shape.arm - 0.2, shape.stem + 0.2)
    second = Outline(
        frame.side,
        frame.rim(t),
        [
            *around(frame, t, r),
            (corner, (upper(u),)),
            *along(upper, u, x),
            (corner, (right(w),)),
            *along(right, w, v),
            (corner, (frame.rim(t),)),
        ],
    )

    v, b = mouth(stem, -1, 0.9, 2.6)
    u, r = mouth(arm, 1, 0.9, 1.5)
    w, x = crossing(parallel(stem, -far), parallel(arm, far), shape.arm + 0.2, shape.stem + 0.2)
    third = Outline(
        frame.side,
        lower(x),
        [
            *along(lower, x, u),
            (corner, (frame.rim(r),)),
            *around(frame, r, b),
            (corner, (right(v),)),
            *along(right, v, w),
            (corner, (lower(x),)),
        ],
    )
    return first, second, third


# endregion

# region: images


def path(color: str, *data: str) -> str:
    return f'<path fill="{color}" d="{"".join(data)}"/>\n'


def mark(shape: Shape, color: str, accent: str, side: float, x: float, y: float) -> str:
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
    return image(math.ceil(end), 48, mark(LOGO, color, accent, 48, 0, 0) + path(ink, data))


def write_images(font_path: Path) -> None:
    if hashlib.sha256(font_path.read_bytes()).hexdigest() != FONT_DIGEST:
        raise SystemExit(f"{font_path} is another version of the font")
    font = TTFont(font_path)
    background = f'<rect width="96" height="96" fill="{NAVY}"/>\n'
    images = {
        "logo.svg": logo(font, NAVY, TEAL, "#1f2328"),
        "logo-dark.svg": logo(font, PAPER, MINT, "#f0f6fc"),
        "icon.svg": image(96, 96, background + mark(ICON, PAPER, MINT, 72, 12, 12)),
    }
    for name, content in images.items():
        (IMAGES / name).write_text(content, "utf-8", newline="\n")


def layer(*paths: tuple[str, str]) -> str:
    """Returns a layer of a launcher icon of 108 dp with the path data, each after its color.

    A place inside of two outlines of one path is not filled.
    """
    elements = "".join(
        f'    <path\n        android:fillColor="{fill}"\n'
        + ('        android:fillType="evenOdd"\n' if data.count("Z") > 1 else "")
        + f'        android:pathData="{data}" />\n'
        for fill, data in paths
    )
    return (
        '<vector xmlns:android="http://schemas.android.com/apk/res/android"\n'
        '    android:width="108dp"\n    android:height="108dp"\n'
        f'    android:viewportWidth="108"\n    android:viewportHeight="108">\n{elements}</vector>\n'
    )


def shape_layer(shape: Shape, color: str, accent: str) -> str:
    """Returns the layer with the shape, whose unit is 1 dp."""
    side = shape.frame.side
    place = (108 - side) / 2
    stem, upper, lower = (outline.data(side, place, place) for outline in outlines(shape))
    return layer((color, stem), (accent, upper), (color, lower))


def book_layers() -> dict[str, str]:
    """Returns the layers with a paperback that opens to the right, and the shape on its cover."""
    left, top, spine, right, bottom, corner = 33.5, 26, 67.5, 74.5, 82, 3.5
    side, center = 24.84, complex(50.5, 50)
    stem, upper, lower = (
        outline.data(side, center.real - side / 2, center.imag - side / 2)
        for outline in outlines(ICON)
    )

    def cover(end: float) -> str:
        arc = f"A{corner},{corner} 0 0 1"
        return (
            f"M{left + corner:g},{top}H{end}V{bottom}H{left + corner:g}{arc} {left},{bottom - corner:g}"
            f"V{top + corner:g}{arc} {left + corner:g},{top}Z"
        )

    def back(start: float) -> str:
        arc = f"A{corner},{corner} 0 0 1"
        return (
            f"M{start},{top}H{right - corner:g}{arc} {right},{top + corner:g}"
            f"V{bottom - corner:g}{arc} {right - corner:g},{bottom}H{start}Z"
        )

    return {
        "foreground": layer(
            (PAPER, cover(spine)), (MINT, back(spine)), (NAVY, stem), (TEAL, upper), (NAVY, lower)
        ),
        "monochrome": layer(
            ("#000000", cover(spine - 1) + stem + upper + lower), ("#000000", back(spine + 0.6))
        ),
    }


def write_resources() -> None:
    icons = {
        SAMPLE / "drawable" / f"{name}_{kind}.xml": shape_layer(shape, *colors)
        for name, shape in (("launcher", ICON), ("launcher_round", ROUND_ICON))
        for kind, colors in (("foreground", (PAPER, MINT)), ("monochrome", ("#000000", "#000000")))
    } | {
        AOZORA / "drawable" / f"launcher_{kind}.xml": content
        for kind, content in book_layers().items()
    }
    for file, content in icons.items():
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(content, "utf-8", newline="\n")


# endregion


def main() -> None:
    parser = argparse.ArgumentParser(description="Draws the logo.")
    commands = parser.add_subparsers(dest="command", required=True)
    svg = commands.add_parser("svg", help="write the images of assets/logo")
    svg.add_argument("font", type=Path, help="the path of IBMPlexSansJP-Bold.ttf")
    commands.add_parser("android", help="write the launcher icons of the sample apps")
    arguments = parser.parse_args()
    if arguments.command == "svg":
        write_images(arguments.font)
    else:
        write_resources()


if __name__ == "__main__":
    main()
