"""bombs.py FOLDER: small fonts that ask for a lot of work or memory, or leave the range of numbers."""
import sys
from fontTools.colorLib.builder import buildCOLR, buildCPAL
from fontTools.fontBuilder import FontBuilder
from fontTools.misc.psCharStrings import T2CharString
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib.tables.otTables import CompositeMode, PaintFormat as F



def crossing(count):
    """A zigzag whose lines all cross in one point."""
    return [(i * 1000 // count, 0) if i % 2 else (1000 - i * 1000 // count, 1000) for i in range(count)]


def curves(count):
    """Like the zigzag, but its curves cross each other more than once."""
    pen = TTGlyphPen(None)
    points = crossing(count)
    pen.moveTo(points[-1])
    for i, point in enumerate(points):
        pen.qCurveTo((i % 3 * 500, 500), point)
    pen.closePath()
    return pen.glyph()


def outline(points):
    if callable(points):
        return points()
    pen = TTGlyphPen(None)
    if points:
        pen.moveTo(points[0])
        for point in points[1:]:
            pen.lineTo(point)
        pen.closePath()
    return pen.glyph()


def solid():
    return {"Format": F.PaintSolid, "PaletteIndex": 0, "Alpha": 0.5}


def radial(count=13):
    last = count - 1
    stops = [{"StopOffset": i / last, "PaletteIndex": i % 2, "Alpha": 0.5} for i in range(count)]
    return {
        "Format": F.PaintRadialGradient, "ColorLine": {"Extend": "reflect", "ColorStop": stops},
        "x0": 0, "y0": 0, "r0": 10, "x1": 300, "y1": 0, "r1": 400,
    }


def shape(paint, name):
    return {"Format": F.PaintGlyph, "Paint": paint, "Glyph": name}


def layers(paints):
    return {"Format": F.PaintColrLayers, "Layers": paints}


def composite(depth, name):
    paint = shape(solid(), name)
    for _ in range(depth):
        paint = {
            "Format": F.PaintComposite, "SourcePaint": paint,
            "CompositeMode": CompositeMode.MULTIPLY, "BackdropPaint": shape(solid(), name),
        }
    return paint


def reference(name):
    return {"Format": F.PaintColrGlyph, "Glyph": name}


def transformed(paint, xx, yy, dx, dy):
    transform = {"xx": xx, "yx": 0, "xy": 0, "yy": yy, "dx": dx, "dy": dy}
    return {"Format": F.PaintTransform, "Paint": paint, "Transform": transform}


def repeat(paint, name):
    """Adds glyphs that refer to each other, so that `name` draws the paint 8,000 times."""
    paints[name + "0"] = layers([paint] * 80)
    paints[name] = layers([reference(name + "0")] * 100)


box = [(-16000, -16000), (16000, -16000), (16000, 16000), (-16000, 16000)]
saw = [(-16000 + i, -16000 if i % 2 else 16000) for i in range(32000)]
em = [(0, 0), (1000, 0), (1000, 1000), (0, 1000)]
away = [(2000 + i // 2, 2000 if i % 2 else 30000) for i in range(32000)]
points = {"box": box, "saw": saw, "em": em, "away": away}
points |= {f"cross{count}": crossing(count) for count in (300, 2000, 16000, 32000)}
points |= {f"crosscurves{count}": lambda count=count: curves(count) for count in (300, 2000, 16000)}
# Every glyph refers to the one before it many times.
paints = {
    "fills": layers([shape(radial(), "box")] * 255),
    "nested": composite(20, "box"),
    "deep": composite(60, "em"),
    "edges": layers([shape(solid(), "saw")] * 255),
}
for level in range(3):
    paints[f"many{level}"] = layers([reference(f"many{level - 1}") if level else shape(radial(), "em")] * 100)
    paints[f"manysaw{level}"] = layers([reference(f"manysaw{level - 1}") if level else shape(solid(), "saw")] * 100)
repeat(shape(solid(), "away"), "hidden")
for name in points:
    if name.startswith("cross"):
        repeat(shape(solid(), name), name + "x")
paints["stopsonce"] = shape(radial(65535), "em")
repeat(reference("stopsonce"), "stops")
directions = {"up": (1, 32767), "down": (1, -32767), "right": (32767, 1), "left": (-32767, 1), "all": (32767, 32767)}
for name, (xx, yy) in directions.items():
    paint = transformed(shape(solid(), "em"), 1, 1, 300, 300)
    for level in range(12):
        paint = transformed(paint, xx, yy, 0, 0)
        if level in (0, 1, 2, 11):
            paints[f"far{name}{level}"] = paint
paints["flat"] = transformed(shape(radial(), "em"), 0, 1, 0, 0)
names = [".notdef", *points, *paints]
builder = FontBuilder(1000, isTTF=True)
builder.setupGlyphOrder(names)
builder.setupCharacterMap({0x41 + i: name for i, name in enumerate(paints)})
builder.setupGlyf({name: outline(points.get(name)) for name in names})
builder.setupHorizontalMetrics({name: (1000, 0) for name in names})
builder.setupHorizontalHeader(ascent=800, descent=-200)
builder.setupNameTable({"familyName": "Bombs", "styleName": "Regular"})
builder.setupOS2(sTypoAscender=800, sTypoDescender=-200, usWinAscent=800, usWinDescent=200)
builder.setupPost()
builder.font["CPAL"] = buildCPAL([[(1.0, 0.0, 0.0, 1.0), (0.0, 0.0, 1.0, 1.0)]])
for file, boxes in (("bombs", {name: (0, 0, 1000, 1000) for name in paints}), ("bombs_unboxed", None)):
    builder.font["COLR"] = buildCOLR(paints, version=1, clipBoxes=boxes, allowLayerReuse=False)
    builder.save(f"{sys.argv[1]}/{file}.ttf")
print("SUMMARY bombs", {names.index(name): name for name in paints})

# Outlines that take a million steps to read and are empty. The painter doesn't read them.
paints = {}
repeat(shape(solid(), "busy"), "steps")
paints["stepsonce"] = shape(solid(), "busy")
names = [".notdef", "busy", *paints]
builder = FontBuilder(1000, isTTF=False)
builder.font.recalcBBoxes = False
builder.setupGlyphOrder(names)
builder.setupCharacterMap({0x41 + i: name for i, name in enumerate(paints)})
empty = T2CharString(program=["endchar"])
busy = T2CharString(program=[0, *["dup", "drop"] * 499000, "drop", "endchar"])
builder.setupCFF("Steps", {}, {name: busy if name == "busy" else empty for name in names}, {})
builder.setupHorizontalMetrics({name: (1000, 0) for name in names})
builder.setupHorizontalHeader(ascent=800, descent=-200)
builder.setupNameTable({"familyName": "Steps", "styleName": "Regular"})
builder.setupOS2(sTypoAscender=800, sTypoDescender=-200, usWinAscent=800, usWinDescent=200)
builder.setupPost()
builder.font["CPAL"] = buildCPAL([[(1.0, 0.0, 0.0, 1.0), (0.0, 0.0, 1.0, 1.0)]])
boxes = {name: (0, 0, 1000, 1000) for name in paints}
builder.font["COLR"] = buildCOLR(paints, version=1, clipBoxes=boxes, allowLayerReuse=False)
builder.save(f"{sys.argv[1]}/steps.otf")
print("SUMMARY steps", {names.index(name): name for name in paints})
