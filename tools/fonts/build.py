# /// script
# requires-python = ">=3.11"
# dependencies = ["fonttools==4.60.1"]
# ///
"""Builds the fonts of `fixtures/fonts`.

`minimal` builds small fonts of boxes. `complete.ttf` has all that the layout
uses, and each of the others lacks one part of it or has one with unusual values.

`subset` cuts the Noto fonts down to the characters of the tests. It takes
`Serif/SubsetOTF/JP/NotoSerifJP-Regular.otf` and
`Sans/SubsetOTF/JP/NotoSansJP-Regular.otf` of
https://github.com/notofonts/noto-cjk. The glyphs get new numbers.
"""

import argparse
import hashlib
import struct
from pathlib import Path

from fontTools import subset
from fontTools.designspaceLib import DesignSpaceDocument
from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.t2CharStringPen import T2CharStringPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTCollection, TTFont
from fontTools.ttLib.tables.DefaultTable import DefaultTable
from fontTools.ttLib.tables.ttProgram import Program
from fontTools.varLib import build as build_variable
from fontTools.varLib.builder import buildVarIdxMap
from fontTools.varLib.varStore import OnlineVarStoreBuilder

ROOT = Path(__file__).resolve().parents[2]
FONTS = ROOT / "fixtures" / "fonts"

# The seconds from 1904 to 2026-01-01, so that a font does not depend on the time of the build.
TIMESTAMP = 3850070400

# region: subsets

# The name and the digest of each source, and the family name of its subset.
SOURCES = {
    "serif": (
        "NotoSerifJP-Regular.otf",
        "2c9a12dbd4f2408c4610c7ee84a108b62d7236c3775baed618c64d9cb44b2f04",
        "Koton Test Serif",
    ),
    "sans": (
        "NotoSansJP-Regular.otf",
        "dff723ba59d57d136764a04b9b2d03205544f7cd785a711442d6d2d085ac5073",
        "Koton Test Sans",
    ),
}

# The files whose characters the subsets have.
TEXTS = [
    "crates/**/*.rs",
    "fixtures/**/*.json",
]

# The characters that the subsets have besides those of the files.
RANGES = [
    (0x0020, 0x007E),  # ASCII
    (0x00A0, 0x00FF),  # Latin-1
    (0x0300, 0x0304),  # combining marks
    (0x2010, 0x2049),  # punctuation
    (0x2500, 0x25FF),  # box drawings, blocks, and geometric shapes
    (0x3000, 0x30FF),  # Japanese punctuation and kana
    (0x3371, 0x33FF),  # squared units
    (0xFE45, 0xFE46),  # sesame dots
    (0xFF00, 0xFF9F),  # full-width and half-width forms
    (0xE0100, 0xE0101),  # variation selectors
]

FEATURES = ["ccmp", "hwid", "kern", "liga", "locl", "mark", "mkmk", "vert", "vrt2"]


def characters() -> set[int]:
    texts = (path.read_text("utf-8") for pattern in TEXTS for path in ROOT.glob(pattern))
    found = {ord(character) for text in texts for character in text}
    for first, last in RANGES:
        found.update(range(first, last + 1))
    return found


def rename(font: TTFont, family: str) -> None:
    postscript = family.replace(" ", "") + "-Regular"
    names = {1: family, 3: postscript, 4: family, 6: postscript}
    table = font["name"]
    # The legal records stay as they are.
    table.names = [record for record in table.names if record.nameID in {0, 2, 7, 13, 14}]
    for name_id, value in names.items():
        table.setName(value, name_id, 3, 1, 0x409)
    cff = font["CFF "].cff
    cff.fontNames = [postscript]
    cff.topDictIndex[0].FullName = family
    cff.topDictIndex[0].FamilyName = family


def build_subset(source: Path, name: str) -> None:
    file_name, digest, family = SOURCES[name]
    actual = hashlib.sha256(source.read_bytes()).hexdigest()
    if actual != digest:
        raise SystemExit(f"{source} is not the expected {file_name}: {actual}")
    options = subset.Options()
    options.layout_features = FEATURES
    options.name_IDs = ["*"]
    options.name_languages = ["*"]
    options.notdef_outline = True
    options.hinting = False
    options.drop_tables += ["DSIG"]
    options.recalc_timestamp = False
    font = subset.load_font(str(source), options)
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=characters())
    subsetter.subset(font)
    rename(font, family)
    subset.save_font(font, str(FONTS / f"{family.replace(' ', '')}-Regular.otf"), options)


# endregion

# region: minimal fonts

EM = 1000
ASCENT = 880
DESCENT = -120

Box = tuple[int, int, int, int]
Glyph = tuple[int, Box | None]

FULL = (50, -70, 950, 830)

# The advance and the ink of each glyph.
GLYPHS: dict[str, Glyph] = {
    ".notdef": (EM, (100, -20, 900, 780)),
    "space": (250, None),
    "ideographicspace": (EM, None),
    "exclam": (300, (100, 0, 200, 700)),
    "question": (450, (50, 0, 400, 700)),
    "A": (600, (20, 0, 580, 700)),
    "a": (500, (50, 0, 450, 500)),
    "exclam.full": (EM, (450, 0, 550, 800)),
    "comma.full": (EM, (100, -80, 300, 120)),
    "period.full": (EM, (100, -80, 350, 170)),
    "bracketleft.full": (EM, (650, -50, 950, 830)),
    "bracketright.full": (EM, (50, -80, 350, 800)),
    "middledot.full": (EM, (400, 280, 600, 480)),
    "ellipsis": (EM, (100, 340, 900, 420)),
    "bullet": (EM, (350, 230, 700, 580)),
    "sesame": (EM, (200, 130, 800, 630)),
    "a.hira": (EM, FULL),
    "ka.hira": (EM, FULL),
    "ki.hira": (EM, FULL),
    "tu.small.hira": (EM, (200, -50, 800, 450)),
    "a.small.hira": (EM, (200, -50, 800, 550)),
    "prolonged": (EM, (100, 340, 900, 420)),
    "ichi.kan": (EM, (50, 340, 950, 420)),
    "yama.kan": (EM, FULL),
    "kawa.kan": (EM, FULL),
    "emdash": (EM, (0, 360, 1000, 400)),
    "horizontalbar": (EM, (0, 360, 1000, 400)),
    "horizontalbar_horizontalbar": (2 * EM, (0, 360, 2000, 400)),
    "boxhorizontal": (EM, (0, 360, 1000, 400)),
    "comma.vert": (EM, (700, 580, 900, 780)),
    "period.vert": (EM, (650, 530, 900, 780)),
    "bracketleft.vert": (EM, (50, -100, 930, 200)),
    "bracketright.vert": (EM, (70, 560, 950, 860)),
    "tu.small.vert": (EM, (300, 50, 900, 550)),
    "a.small.vert": (EM, (300, 50, 900, 650)),
    "prolonged.vert": (EM, (460, -20, 540, 780)),
    **{f"digit{digit}": (560, (60, 0, 500, 700)) for digit in range(10)},
    **{f"digit{digit}.half": (500, (50, 0, 450, 700)) for digit in range(10)},
}

CHARACTERS: dict[int, str] = {
    0x0020: "space",
    0x0021: "exclam",
    0x003F: "question",
    0x0041: "A",
    0x0061: "a",
    0x2014: "emdash",
    0x2015: "horizontalbar",
    0x2022: "bullet",
    0x2026: "ellipsis",
    0x2500: "boxhorizontal",
    0x3000: "ideographicspace",
    0x3001: "comma.full",
    0x3002: "period.full",
    0x300C: "bracketleft.full",
    0x300D: "bracketright.full",
    0x3041: "a.small.hira",
    0x3042: "a.hira",
    0x304B: "ka.hira",
    0x304D: "ki.hira",
    0x3063: "tu.small.hira",
    0x30FB: "middledot.full",
    0x30FC: "prolonged",
    0x4E00: "ichi.kan",
    0x5C71: "yama.kan",
    0x5DDD: "kawa.kan",
    0xFE45: "sesame",
    0xFF01: "exclam.full",
    **{0x30 + digit: f"digit{digit}" for digit in range(10)},
}

DASH_LIGATURE = "feature liga { sub horizontalbar horizontalbar by horizontalbar_horizontalbar; } liga;"
HALF_WIDTH_DIGITS = (
    "feature hwid {"
    + "".join(f"sub digit{digit} by digit{digit}.half;" for digit in range(10))
    + "} hwid;"
)
# In Japanese text, `3` has the glyph of `0`.
JAPANESE_DIGIT = """
languagesystem latn dflt;
languagesystem kana dflt;
feature ccmp {
    script kana;
    sub digit3 by digit0;
} ccmp;
"""
NEGATIVE_ADVANCE = "feature kern { pos A <0 0 -1200 0>; } kern;"
BOX_SUBSTITUTION = """
feature ccmp {
    sub .notdef by .notdef .notdef;
    sub kawa.kan by .notdef;
} ccmp;
"""
VERTICAL_FORMS = """
feature vert {
    sub comma.full by comma.vert;
    sub period.full by period.vert;
    sub bracketleft.full by bracketleft.vert;
    sub bracketright.full by bracketright.vert;
    sub tu.small.hira by tu.small.vert;
    sub a.small.hira by a.small.vert;
    sub prolonged by prolonged.vert;
} vert;
"""


def build_minimal(
    name: str,
    *,
    without: tuple[int, ...] = (),
    added: dict[int, str] | None = None,
    changed: dict[str, Glyph] | None = None,
    features: tuple[str, ...] = (DASH_LIGATURE, HALF_WIDTH_DIGITS, VERTICAL_FORMS),
    vertical_metrics: bool = True,
    line: tuple[int, int] = (ASCENT, DESCENT),
) -> TTFont:
    glyphs = GLYPHS | (changed or {})
    builder = FontBuilder(EM, isTTF=True)
    builder.setupHead(unitsPerEm=EM, created=TIMESTAMP, modified=TIMESTAMP)
    builder.setupGlyphOrder(list(glyphs))
    characters = CHARACTERS | (added or {})
    builder.setupCharacterMap(
        {code: glyph for code, glyph in characters.items() if code not in without}
    )
    outlines = {}
    for glyph, (_, ink) in glyphs.items():
        pen = TTGlyphPen(None)
        if ink is not None:
            left, bottom, right, top = ink
            pen.moveTo((left, bottom))
            pen.lineTo((left, top))
            pen.lineTo((right, top))
            pen.lineTo((right, bottom))
            pen.closePath()
        outlines[glyph] = pen.glyph()
    builder.setupGlyf(outlines)
    builder.setupHorizontalMetrics(
        {glyph: (advance, ink[0] if ink else 0) for glyph, (advance, ink) in glyphs.items()}
    )
    builder.setupHorizontalHeader(ascent=line[0], descent=line[1])
    if vertical_metrics:
        builder.setupVerticalMetrics(
            {glyph: (EM, ASCENT - ink[3] if ink else 0) for glyph, (_, ink) in glyphs.items()}
        )
        builder.setupVerticalHeader(ascent=EM // 2, descent=-EM // 2)
    builder.setupOS2(sTypoAscender=line[0], sTypoDescender=line[1], sTypoLineGap=0)
    builder.setupPost()
    builder.setupNameTable({"familyName": f"Koton Minimal {name}", "styleName": "Regular"})
    if features:
        addOpenTypeFeaturesFromString(builder.font, "\n".join(features))
    builder.font.recalcTimestamp = False
    return builder.font


def with_cff(font: TTFont, name: str, *, vertical_origins: bool = True) -> TTFont:
    """Replaces the outlines of `font` with the same ones in a `CFF` table."""
    metrics = font["hmtx"].metrics
    char_strings = {}
    for glyph, outline in font.getGlyphSet().items():
        pen = T2CharStringPen(metrics[glyph][0], None)
        outline.draw(pen)
        char_strings[glyph] = pen.getCharString()
    for table in ("glyf", "loca", "maxp"):
        del font[table]
    font.sfntVersion = "OTTO"
    builder = FontBuilder(font=font)
    builder.setupCFF(f"KotonMinimal-{name}", {}, char_strings, {})
    if vertical_origins:
        builder.setupVerticalOrigins({}, defaultVerticalOrigin=ASCENT)
    builder.setupMaxp()
    builder.setupPost(keepGlyphNames=False)
    return font


def without_os2(font: TTFont) -> TTFont:
    del font["OS/2"]
    return font


def with_character_ids(font: TTFont, changed: dict[int, int]) -> TTFont:
    """Gives the characters of `changed` other glyph ids, which can be beyond the glyphs of `font`."""
    ids = {code: font.getGlyphID(glyph) for code, glyph in font.getBestCmap().items()} | changed
    groups = b"".join(struct.pack(">3I", code, code, ids[code]) for code in sorted(ids))
    table = DefaultTable("cmap")
    # One table of format 12 for Unicode, whose glyph ids have 32 bits.
    table.data = (
        struct.pack(">4HI", 0, 1, 3, 10, 12)
        + struct.pack(">2H3I", 12, 0, 16 + len(groups), 0, len(ids))
        + groups
    )
    font["cmap"] = table
    return font


def build_wide_ids() -> TTFont:
    """Builds a font whose `川` has an id with the lower 16 bits of that of `山`."""
    font = build_minimal("wide-ids")
    return with_character_ids(font, {0x5DDD: 0x10000 + font.getGlyphID("yama.kan")})


def build_hinted() -> TTFont:
    """Builds a font whose instructions move the upper edge of `山` down to the baseline."""
    font = build_minimal("hinted")
    program = Program()
    program.fromAssembly(["SVTCA[0]", "PUSHB[3]", "1 0 2 0", "SCFS[]", "SCFS[]", "IUP[0]", "IUP[1]"])
    font["glyf"]["yama.kan"].program = program
    font["maxp"].maxSizeOfInstructions = len(program.getBytecode())
    font["maxp"].maxStackElements = 4
    return font


def build_weights() -> TTFont:
    """Builds a font with a `wght` axis on which `A` and `a` grow wider."""
    light = build_minimal("variable")
    bold = build_minimal(
        "variable",
        changed={"A": (800, (20, 0, 780, 700)), "a": (700, (50, 0, 650, 500))},
    )
    space = DesignSpaceDocument()
    space.addAxisDescriptor(tag="wght", name="Weight", minimum=400, default=400, maximum=900)
    space.addSourceDescriptor(font=light, location={"Weight": 400})
    space.addSourceDescriptor(font=bold, location={"Weight": 900})
    font, _, _ = build_variable(space, exclude=["STAT"])
    font.recalcTimestamp = False
    return font


def build_heights(*, bearing_changes: bool = False) -> TTFont:
    """Builds a `CFF2` font without vertical origins, on whose `wght` axis `一` grows higher.

    With `bearing_changes`, the font states that the top side bearing of `一` shrinks more than
    the character grows, so that its origin moves down.
    """
    light, bold = (
        with_cff(
            build_minimal("no-origins", changed={"ichi.kan": (EM, (50, 340, 950, top))}),
            "no-origins",
            vertical_origins=False,
        )
        for top in (420, 520)
    )
    space = DesignSpaceDocument()
    space.addAxisDescriptor(tag="wght", name="Weight", minimum=400, default=400, maximum=900)
    space.addSourceDescriptor(font=light, location={"Weight": 400})
    space.addSourceDescriptor(font=bold, location={"Weight": 900})
    font, _, _ = build_variable(space, exclude=["STAT"])
    if bearing_changes:
        glyphs = font.getGlyphOrder()
        store = OnlineVarStoreBuilder(["wght"])
        store.setSupports([{}, {"wght": (0, 1, 1)}])
        changes = [store.storeDeltas([-130 if glyph == "ichi.kan" else 0]) for glyph in glyphs]
        unchanged = store.storeDeltas([0])
        table = font["VVAR"].table
        table.VarStore = store.finish()
        table.AdvHeightMap = buildVarIdxMap([unchanged] * len(glyphs), glyphs)
        table.TsbMap = buildVarIdxMap(changes, glyphs)
    font.recalcTimestamp = False
    return font


def build_all_minimal() -> None:
    directory = FONTS / "minimal"
    directory.mkdir(parents=True, exist_ok=True)
    short_bar = (EM, (50, 360, 950, 400))
    fonts = {
        "complete": build_minimal("complete"),
        "no-sesame-mark": build_minimal("no-sesame-mark", without=(0xFE45,)),
        "no-bullet": build_minimal("no-bullet", without=(0x2022,)),
        "no-emphasis-marks": build_minimal("no-emphasis-marks", without=(0x2022, 0xFE45)),
        "no-dash": build_minimal(
            "no-dash",
            changed={"horizontalbar": short_bar, "emdash": short_bar},
            features=(HALF_WIDTH_DIGITS, VERTICAL_FORMS),
        ),
        "no-dash-characters": build_minimal(
            "no-dash-characters",
            without=(0x2014, 0x2015, 0x2500),
            features=(HALF_WIDTH_DIGITS, VERTICAL_FORMS),
        ),
        "no-bar": build_minimal(
            "no-bar",
            without=(0x2500,),
            changed={"horizontalbar": short_bar, "emdash": short_bar},
            features=(HALF_WIDTH_DIGITS, VERTICAL_FORMS),
        ),
        "no-dash-ligature": build_minimal(
            "no-dash-ligature", features=(HALF_WIDTH_DIGITS, VERTICAL_FORMS)
        ),
        "no-long-dash": build_minimal("no-long-dash", without=(0x2500,)),
        # The bar can be up to 10 thicker or higher than the dash.
        "thick-bar": build_minimal(
            "thick-bar", changed={"boxhorizontal": (EM, (0, 353, 1000, 408))}
        ),
        "high-bar": build_minimal(
            "high-bar", changed={"boxhorizontal": (EM, (0, 375, 1000, 415))}
        ),
        "near-bar": build_minimal(
            "near-bar", changed={"boxhorizontal": (EM, (0, 364, 1000, 412))}
        ),
        "only-em-dash": build_minimal(
            "only-em-dash",
            without=(0x2015, 0x2500),
            changed={"emdash": (800, (50, 300, 750, 350))},
            features=(HALF_WIDTH_DIGITS, VERTICAL_FORMS),
        ),
        "no-vertical-forms": build_minimal(
            "no-vertical-forms", features=(DASH_LIGATURE, HALF_WIDTH_DIGITS)
        ),
        "vertical-punctuation": build_minimal(
            "vertical-punctuation",
            added={0xFE11: "comma.vert", 0xFE12: "period.vert"},
            features=(DASH_LIGATURE, HALF_WIDTH_DIGITS),
        ),
        "visible-controls": build_minimal(
            "visible-controls",
            added={0x0009: "ichi.kan", 0x0600: "yama.kan", 0x2028: "kawa.kan"},
        ),
        # A substitution of the box takes away the property by which shaping hides a character.
        "substituted-box": build_minimal(
            "substituted-box",
            features=(DASH_LIGATURE, HALF_WIDTH_DIGITS, BOX_SUBSTITUTION, VERTICAL_FORMS),
        ),
        "only-vrt2": build_minimal(
            "only-vrt2",
            features=(
                DASH_LIGATURE,
                HALF_WIDTH_DIGITS,
                VERTICAL_FORMS.replace("feature vert", "feature vrt2").replace("} vert;", "} vrt2;"),
            ),
        ),
        "no-vertical-metrics": build_minimal("no-vertical-metrics", vertical_metrics=False),
        "tall-line": build_minimal("tall-line", line=(1160, -288)),
        "no-line": build_minimal("no-line", line=(0, 0)),
        "only-hhea": without_os2(build_minimal("only-hhea", line=(900, -100))),
        "wide-digits": build_minimal(
            "wide-digits",
            changed={"digit3": (600, (60, 0, 540, 700))},
            features=(DASH_LIGATURE, VERTICAL_FORMS),
        ),
        "narrow-punctuation": build_minimal(
            "narrow-punctuation",
            changed={
                "comma.full": (500, (100, -80, 300, 120)),
                "period.full": (500, (100, -80, 350, 170)),
                "bracketleft.full": (500, (150, -50, 450, 830)),
                "bracketright.full": (500, (50, -80, 350, 800)),
                "middledot.full": (500, (150, 280, 350, 480)),
            },
        ),
        "negative-advance": build_minimal(
            "negative-advance",
            features=(DASH_LIGATURE, HALF_WIDTH_DIGITS, NEGATIVE_ADVANCE, VERTICAL_FORMS),
        ),
        "wide-ids": build_wide_ids(),
        "hinted": build_hinted(),
        # The fonts of a set. The capitals of each have another height, and its line another center.
        "capitals": build_minimal(
            "capitals",
            added={0x0048: "H", 0x00E9: "eacute"},
            changed={"H": (700, (50, 0, 650, 700)), "eacute": (500, (50, 0, 450, 700))},
        ),
        "latin": build_minimal(
            "latin",
            without=tuple(code for code in CHARACTERS if code > 0x7E),
            added={0x0048: "H"},
            changed={
                "H": (600, (50, 0, 550, 600)),
                "A": (640, (20, 0, 620, 600)),
                "a": (400, (50, 0, 350, 400)),
                "space": (200, None),
            },
            features=(),
            vertical_metrics=False,
            line=(750, -250),
        ),
        "symbols": build_minimal(
            "symbols",
            without=tuple(CHARACTERS),
            added={
                0x0048: "H",
                0x00E9: "eacute",
                0x266A: "note",
                0x338F: "kilogram",
                0x6D77: "umi.kan",
            },
            changed={
                "H": (500, (50, 0, 450, 500)),
                "eacute": (440, (50, 0, 390, 500)),
                "note": (EM, (300, 0, 700, 600)),
                "kilogram": (EM, (50, 0, 950, 600)),
                "umi.kan": (EM, (50, -150, 950, 750)),
            },
            features=(),
            line=(800, -200),
        ),
        "narrow-digits": build_minimal(
            "narrow-digits",
            without=(0x0032,),
            changed={f"digit{digit}": (400, (50, 0, 350, 600)) for digit in range(10)},
            features=(JAPANESE_DIGIT,),
        ),
        "no-digit-one": build_minimal("no-digit-one", without=(0x0031,), features=()),
        "no-question": build_minimal("no-question", without=(0x003F,)),
        "no-exclamation": build_minimal("no-exclamation", without=(0x0021,)),
        "variable": build_weights(),
        "cff": with_cff(build_minimal("cff"), "cff"),
        "no-origins": with_cff(build_minimal("no-origins"), "no-origins", vertical_origins=False),
        "no-origins-variable": build_heights(),
        "no-origins-moving": build_heights(bearing_changes=True),
    }
    for name, font in fonts.items():
        extension = "ttf" if "glyf" in font else "otf"
        font.save(directory / f"{name}.{extension}")
    collection = TTCollection()
    collection.fonts = [
        TTFont(directory / f"{name}.ttf", recalcTimestamp=False)
        for name in ("complete", "no-sesame-mark")
    ]
    collection.save(directory / "collection.ttc")


# endregion


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("minimal")
    subsets = commands.add_parser("subset")
    for name, (file_name, _, _) in SOURCES.items():
        subsets.add_argument(f"--{name}", type=Path, required=True, help=f"the path of {file_name}")
    arguments = parser.parse_args()
    if arguments.command == "minimal":
        build_all_minimal()
    else:
        for name in SOURCES:
            build_subset(getattr(arguments, name), name)


if __name__ == "__main__":
    main()
