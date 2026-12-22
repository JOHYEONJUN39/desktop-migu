#!/usr/bin/env python3
"""Make the app's plump, round lettering and embed only the glyphs it uses.

Pass a directory with the Korean build of Noto Sans CJK, which also draws the
Japanese and Simplified Chinese forms of every character:
    tools/fonts.py ~/Library/Fonts
    tools/fonts.py ~/Library/Fonts site [output-directory]
    https://github.com/notofonts/noto-cjk

Every stroke ends in a half circle of its own width and then gains a little
weight, so all four languages share one hand. Requires fontTools, NumPy and
SciPy (pip install fonttools numpy scipy).
"""
import json
import pathlib
import re
import string
import sys
from multiprocessing import Pool

import numpy as np
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.t2CharStringPen import T2CharStringPen
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from scipy import ndimage

ROOT = pathlib.Path(__file__).resolve().parent.parent
# Source weight: how much every edge grows, in thousandths of an em.
WEIGHTS = {"Medium": 5, "Bold": 11}
LANGUAGES = {"KR": ("Korean", "English"), "JP": ("Japanese",), "SC": ("Chinese",)}
LOCALES = {"KR": None, "JP": "JAN ", "SC": "ZHS "}
# Inner corners fill in with this radius, like ink on cloth.
INK = 9
# Edges count as opposite, or squarely so, from these angles on (as cosines).
OPPOSITE = np.cos(np.radians(130))
SQUARE = np.cos(np.radians(165))
PAD = 48


def characters(languages):
    """The text of these languages in strings.rs, and nothing else."""
    source = (ROOT / "src/strings.rs").read_text()
    found = set()
    for language in languages:
        block = re.search(
            rf"Self::{language} => &Strings \{{(.*?)\n            \}}", source, re.S
        )
        for text in re.findall(r'"([^"]*)"', block[1]):
            found.update(map(ord, text))
    # The size control draws its percentage one glyph at a time.
    found.update(map(ord, "0123456789%"))
    return found


def polygons(font, name):
    """Flatten an outline to closed polylines."""
    pen = DecomposingRecordingPen(font.getGlyphSet())
    font.getGlyphSet()[name].draw(pen)
    out, line = [], []
    for op, args in pen.value:
        if op == "moveTo":
            line = [args[0]]
        elif op == "lineTo":
            line.append(args[0])
        elif op == "curveTo":
            a, (b, c, d) = np.array(line[-1], float), np.array(args, float)
            for t in np.linspace(0, 1, 17)[1:]:
                s = 1 - t
                line.append(
                    tuple(s**3 * a + 3 * s * s * t * b + 3 * s * t * t * c + t**3 * d)
                )
        elif op in ("closePath", "endPath"):
            out.append(np.array(line, float))
    return out


def raster(lines, low, shape):
    """Nonzero winding at the center of every unit square."""
    winding = np.zeros((shape[0], shape[1] + 1), np.int32)
    for line in lines:
        for (x0, y0), (x1, y1) in zip(line - low, np.roll(line, -1, 0) - low):
            if y0 == y1:
                continue
            sign = 1 if y1 > y0 else -1
            if sign < 0:
                x0, y0, x1, y1 = x1, y1, x0, y0
            rows = np.arange(int(np.ceil(y0 - 0.5)), int(np.ceil(y1 - 0.5)))
            x = x0 + (rows + 0.5 - y0) * (x1 - x0) / (y1 - y0)
            np.add.at(winding, (rows, np.ceil(x - 0.5).astype(int)), sign)
    return np.cumsum(winding, 1)[:, :-1] != 0


inside = ndimage.distance_transform_edt


def grown(mask, r):
    return inside(~mask) <= r


def rounded(shape):
    """Roll a disc along the middle of every stroke, as wide as it fits.

    A point in the middle touches two edges on opposite sides. On the way into
    a corner, the two edges it touches close in on each other instead. Leaving
    those points out rounds the corner and nothing else.
    """
    depth, nearest = ndimage.distance_transform_edt(shape, return_indices=True)
    grid = np.indices(shape.shape)
    facing = np.ones(shape.shape)
    for dy, dx in ((0, 1), (1, 0), (1, 1), (1, -1)):
        near = np.roll(nearest, (-dy, -dx), (1, 2))
        at = grid + np.array([dy, dx])[:, None, None] * 0.5
        a, b = nearest - at, near - at
        length = np.hypot(*a) * np.hypot(*b)
        facing = np.minimum(facing, (a * b).sum(0) / np.maximum(length, 1e-6))
    out = np.zeros_like(shape)
    # No stroke is this thin. Only the very tip of a corner is.
    middle = (facing < OPPOSITE) & (depth > 14)
    # Near a slanted corner a few points still pass. Any real stroke has edges
    # squarely opposite each other somewhere along its middle.
    lines, _ = ndimage.label(middle, np.ones((3, 3)))
    middle &= np.isin(lines, np.unique(lines[middle & (facing < SQUARE)]))
    for y, x in zip(*np.nonzero(middle)):
        r = depth[y, x]
        n = int(r)
        yy, xx = np.ogrid[-n : n + 1, -n : n + 1]
        out[y - n : y + n + 1, x - n : x + n + 1] |= yy * yy + xx * xx < r * r
    return out & shape


def contours(field):
    """Trace the zero level of a signed field, with ink on the left."""
    h, w = field.shape
    ink = field > 0
    cases = (
        ink[:-1, :-1] * 1 + ink[:-1, 1:] * 2 + ink[1:, 1:] * 4 + ink[1:, :-1] * 8
    )
    # Edges of a cell: bottom, right, top, left. Enter at one, leave by another.
    table = {
        1: [(0, 3)], 2: [(1, 0)], 3: [(1, 3)], 4: [(2, 1)], 5: [(0, 3), (2, 1)],
        6: [(2, 0)], 7: [(2, 3)], 8: [(3, 2)], 9: [(0, 2)], 10: [(1, 0), (3, 2)],
        11: [(1, 2)], 12: [(3, 1)], 13: [(0, 1)], 14: [(3, 0)],
    }

    def edge(y, x, e):
        return [(y, x, 0), (y, x + 1, 1), (y + 1, x, 0), (y, x, 1)][e]

    def point(y, x, up):
        a = field[y, x]
        b = field[y + 1, x] if up else field[y, x + 1]
        t = a / (a - b)
        return (x + (0 if up else t), y + (t if up else 0))

    step = {}
    for y, x in zip(*np.nonzero((cases > 0) & (cases < 15))):
        for a, b in table[int(cases[y, x])]:
            step[edge(y, x, a)] = edge(y, x, b)
    out = []
    while step:
        first, at = next(iter(step.items()))
        del step[first]
        loop = [first]
        while at != first:
            loop.append(at)
            at = step.pop(at)
        out.append(np.array([point(*e) for e in loop]))
    return out


def simplify(loop, tolerance):
    """Douglas-Peucker on a closed line."""
    far = int(np.argmax(((loop - loop[0]) ** 2).sum(1)))
    keep = {0, far}
    closed = np.vstack([loop, loop[:1]])
    work = [(0, far), (far, len(loop))]
    while work:
        a, b = work.pop()
        if b - a < 2:
            continue
        p, d = closed[a + 1 : b] - closed[a], closed[b] - closed[a]
        length = np.hypot(*d)
        off = (
            np.abs(p[:, 0] * d[1] - p[:, 1] * d[0]) / length
            if length
            else np.hypot(*p.T)
        )
        i = int(np.argmax(off))
        if off[i] > tolerance:
            keep.add(a + 1 + i)
            work += [(a, a + 1 + i), (a + 1 + i, b)]
    return loop[sorted(keep)]


def redraw(job):
    name, lines, growth = job
    if not lines:
        return name, []
    points = np.vstack(lines)
    low = np.floor(points.min(0)) - PAD
    w, h = (np.ceil(points.max(0)) + PAD - low).astype(int)
    source = raster(lines, low, (h, w))
    shape = rounded(source)
    # Losing a dot or a stroke would spell another character.
    lost = inside(source & ~grown(shape, 1.0)).max()
    marks, count = ndimage.label(source)
    kept = set(np.unique(marks[shape])) - {0}
    if len(kept) != count or lost > 0.75 * inside(source).max():
        raise ValueError(f"{name} lost a stroke")
    shape = ~grown(~grown(shape, growth + INK), INK)
    field = ndimage.gaussian_filter(inside(shape) - inside(~shape), 2.5)
    # Cell centers sit half a unit in. Keep the growth inside the advance.
    shift = low + (0.5 + growth, 0.5)
    return name, [
        simplify(loop, 0.35) + shift for loop in contours(field) if len(loop) > 12
    ]


def localized(font, locale):
    """Point the character map straight at one language's own forms."""
    if locale is None:
        return
    gsub, change = font["GSUB"].table, {}
    for script in gsub.ScriptList.ScriptRecord:
        for record in script.Script.LangSysRecord:
            if record.LangSysTag != locale:
                continue
            for i in record.LangSys.FeatureIndex:
                feature = gsub.FeatureList.FeatureRecord[i]
                if feature.FeatureTag != "locl":
                    continue
                for j in feature.Feature.LookupListIndex:
                    for table in gsub.LookupList.Lookup[j].SubTable:
                        table = getattr(table, "ExtSubTable", table)
                        change.update(getattr(table, "mapping", {}))
    for table in font["cmap"].tables:
        if table.format != 14:
            table.cmap = {c: change.get(g, g) for c, g in table.cmap.items()}


def make(folder, weight, region, text, target, pool):
    font = TTFont(folder / f"NotoSansCJKkr-{weight}.otf")
    localized(font, LOCALES[region])
    options = Options()
    options.layout_features = ["kern"]
    options.hinting = False
    options.desubroutinize = True
    options.notdef_outline = True
    options.drop_tables += ["vhea", "vmtx", "VORG", "BASE", "DSIG"]
    subsetter = Subsetter(options)
    subsetter.populate(unicodes=text)
    subsetter.subset(font)
    growth = WEIGHTS[weight]
    order = font.getGlyphOrder()
    cff = font["CFF "].cff
    top = cff.topDictIndex[0]
    jobs = [(name, polygons(font, name), growth) for name in order]
    for name, loops in pool.imap_unordered(redraw, jobs):
        advance = font["hmtx"][name][0] + 2 * growth
        private = top.CharStrings[name].private
        pen = T2CharStringPen(advance - private.nominalWidthX, None)
        for loop in loops:
            loop = [tuple(map(int, p)) for p in np.rint(loop)]
            pen.moveTo(loop[0])
            for p in loop[1:]:
                pen.lineTo(p)
            pen.closePath()
        drawn = pen.getCharString(private, cff.GlobalSubrs)
        drawn.fdSelectIndex = getattr(top.CharStrings[name], "fdSelectIndex", None)
        top.CharStrings[name] = drawn
        left = min((int(l[:, 0].min()) for l in loops), default=0)
        font["hmtx"][name] = (advance, left)
    # A modified font goes by its own name.
    family, style = f"Migu Round {region}", weight
    ps = f"MiguRound{region}-{style}"
    names = font["name"]
    keep = {n.nameID: n.toUnicode() for n in names.names if n.nameID in (0, 13, 14)}
    names.names = []
    keep |= {1: family, 2: "Regular", 3: ps, 4: f"{family} {style}", 6: ps}
    for i, text in keep.items():
        names.setName(text, i, 3, 1, 0x409)
    cff.fontNames[0] = ps
    for key in ("FullName", "FamilyName", "Notice", "Copyright"):
        top.rawDict.pop(key, None)
    for part in getattr(top, "FDArray", []):
        part.rawDict["FontName"] = ps
    if target.suffix == ".woff":
        font.flavor = "woff"
    font.save(target)
    print(f"{target.name}: {len(order)} glyphs, {target.stat().st_size:,} bytes")


def site(folder, pool, fonts):
    """Headings in the round hand, and plain Wanted Sans for longer text."""
    words = json.loads((ROOT / "web/words.json").read_text(encoding="utf-8"))
    plain = {ord(c) for c in string.printable if c.isprintable()}
    fonts.mkdir(parents=True, exist_ok=True)
    text = {}
    for region, codes in {"KR": ("ko", "en"), "JP": ("ja",), "SC": ("zh",)}.items():
        strings = json.dumps([words[code] for code in codes], ensure_ascii=False)
        text[region] = plain | {ord(c) for c in strings if c.isprintable()}
        make(folder, "Bold", region, text[region], fonts / f"MiguRound{region}-Bold.woff", pool)
    for weight in ("Medium", "Bold"):
        font = TTFont(folder / f"WantedSans-{weight}.otf")
        options = Options()
        options.hinting = False
        options.name_IDs = [0, 13, 14]
        subsetter = Subsetter(options)
        subsetter.populate(unicodes=text["KR"] | {ord("●")})
        subsetter.subset(font)
        font.flavor = "woff"
        font.save(fonts / f"WantedSans-{weight}.woff")


if __name__ == "__main__":
    if not 2 <= len(sys.argv) <= 4 or (len(sys.argv) > 2 and sys.argv[2] != "site"):
        sys.exit(__doc__)
    folder = pathlib.Path(sys.argv[1]).expanduser()
    with Pool() as pool:
        if sys.argv[2:]:
            fonts = pathlib.Path(sys.argv[3]).resolve() if len(sys.argv) == 4 else ROOT / "web/public/fonts"
            site(folder, pool, fonts)
        else:
            for weight in WEIGHTS:
                for region, languages in LANGUAGES.items():
                    target = ROOT / "assets/fonts" / f"MiguRound{region}-{weight}.otf"
                    make(folder, weight, region, characters(languages), target, pool)
