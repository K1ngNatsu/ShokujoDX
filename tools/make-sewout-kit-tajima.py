# Makes one sew-out kit for the owner's Tajima TMEX-C1201 with all that a
# machine or fabric must show after the phases P25 to P33
# (docs/design/open-work.md, section 2): the files are in folders that are
# numbered in the order to sew them, with one checklist.
#
#   1-machine/       the kit of P26: functions at a stitch, needle out
#   2-applique/      the kit of P29: the frame goes out, the covers
#   3-decorative/    blends, even density, the hand look, a jagged edge, a
#                    cord (P31)
#   4-fonts/         outline, two-color, shadow, applique and foam fonts (P32)
#   5-stitch-control/  the settings of P25
#
# Use:  python tools/make-sewout-kit-tajima.py [<folder>]
#       (the folder: out/tajima-sewout if not given; build emb-cli first:
#       cargo build --release -p emb-cli)
#       A folder that has files is refused: they can have the answers of a
#       sew-out. Give a new folder then.

import datetime
import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TOOLS = os.path.join(ROOT, "tools")
# The helpers of the kit of P17.
_spec = importlib.util.spec_from_file_location("kit17", os.path.join(TOOLS, "make-sewout-kit.py"))
kit17 = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(kit17)

MACHINE = "tajima_tmex_c1201"

# The font packages, and the sheets: the file (at most 8 letters), the font,
# the capital height in mm, the text, and what the sheet has.
PACKAGES = ["outline", "foam"]
FONTS = [
    ("01OUTLN", "slab-outline", "30", "ABS", "An outline font, 30 mm"),
    ("02TWOCOL", "varsity-two-color", "45", "AR", "A font with an edge in a second color, 45 mm"),
    ("03SHADOW", "varsity-shadow", "30", "ABS", "A font with a shadow in a second color, 30 mm"),
    ("04APPLIQ", "slab-applique", "50", "A", "An applique letter, 50 mm: two stops"),
    ("05FOAM", "block-foam", "25", "NO", "Letters over 3 mm foam, 25 mm"),
]


def rect(x, y, w, h):
    return [{"M": [x, y]}, {"L": [x + w, y]}, {"L": [x + w, y + h]}, {"L": [x, y + h]}, "Z"]


def oval(x, y, rx, ry):
    k = 0.5522847498
    return [{"M": [x + rx, y]},
            {"C": [[x + rx, y + k * ry], [x + k * rx, y + ry], [x, y + ry]]},
            {"C": [[x - k * rx, y + ry], [x - rx, y + k * ry], [x - rx, y]]},
            {"C": [[x - rx, y - k * ry], [x - k * rx, y - ry], [x, y - ry]]},
            {"C": [[x + k * rx, y - ry], [x + rx, y - k * ry], [x + rx, y]]}, "Z"]


def fill(outer, **params):
    p = {"spacing_mm": 0.4, "angle_deg": 0.0, "stitch_length_mm": 3.5, "underlay": {"mode": "auto"}}
    p.update(params)
    return {"type": "fill", "outer": outer, "params": p}


def satin(x, y, w, h, **params):
    p = {"spacing_mm": 0.4, "pull_compensation_mm": 0.2, "short_stitches": True, "underlay": {"mode": "auto"}}
    p.update(params)
    return {"type": "satin", "geometry": {"rail_a": [{"M": [x, y]}, {"L": [x, y + h]}],
                                          "rail_b": [{"M": [x + w, y]}, {"L": [x + w, y + h]}]}, "params": p}


def shares(layers):
    """The rows of each layer of a blend (emb_model::blend::RowShare)."""
    start = [0.0] * 5
    for layer in layers:
        end = [a + b for a, b in zip(start, layer)]
        yield {"from": start, "to": end}
        start = end


THREE = [[100, 50, 0, 0, 0], [0, 50, 100, 50, 0], [0, 0, 0, 50, 100]]
TWO = [[100, 75, 50, 25, 0], [0, 25, 50, 75, 100]]


def blend(shape, layers, threads, group):
    out = []
    for n, (share, thread) in enumerate(zip(shares(layers), threads)):
        kind = json.loads(json.dumps(shape))
        kind["params"]["share"] = share
        if n:
            kind["params"]["underlay"] = {"mode": "none"}
        out.append((thread, kind, group))
    return out


def wave(x, y, length, up):
    third = length / 3
    return [{"M": [x, y]}, {"C": [[x + third, y - up], [x + 2 * third, y + up], [x + length, y]]}]


# The designs of 3-decorative: the file, what it is, its threads, and its
# objects (thread, kind, group).
DECORATIVE = [
    ("01BLEND", "Blends: a fill and a column in three colors, an oval in two colors",
     [("Dark", "#5a1e6e"), ("Middle", "#e8505b"), ("Light", "#f9b233")],
     blend(fill(rect(-45, -20, 40, 40)), THREE, [0, 1, 2], 1)
     + blend(satin(3, -20, 8, 40), THREE, [0, 1, 2], 2)
     + blend(fill(oval(32, 0, 15, 20)), TWO, [0, 2], 3)),
    ("02EVEN", "Contour fill: left as before, right with even density", [("Teal", "#14828c")],
     [(0, fill(oval(-20, 0, 16, 12), pattern={"type": "contour"}, stitch_length_mm=2.5), None),
      (0, fill(oval(20, 0, 16, 12), pattern={"type": "contour"}, stitch_length_mm=2.5, even_density=True), None)]),
    ("03HAND", "The hand look on a fill and on a line; a column with one jagged side", [("Green", "#28965a")],
     [(0, fill(rect(-40, -12, 24, 24), hand_look={"along_mm": 0.6, "across_mm": 0.3, "thick_percent": 10.0}), None),
      (0, {"type": "running", "path": wave(-8, 0, 26, 24),
           "params": {"stitch_length_mm": 3.5, "repeats": 1,
                      "hand_look": {"along_mm": 0.6, "across_mm": 0.4}}}, None),
      (0, satin(26, -12, 8, 24, jagged_mm=0.0, jagged_b_mm=2.0), None)]),
    ("04CORD", "A line for a cord 2 mm wide: a run, a stop, the zigzag over the cord", [("Tan", "#a07850")],
     [(0, {"type": "running", "path": wave(-30, 0, 60, 30),
           "params": {"stitch_length_mm": 2.5, "cording": True, "cord": {"width_mm": 2.0}}}, None)]),
]


def hoop(name):
    return {"selection": {"kind": "preset", "id": name}, "center": [0.0, 0.0]}


def for_the_tajima(start):
    """Puts a project of another kit in a hoop of the Tajima, not turned."""
    with open(start, encoding="utf-8") as f:
        p = json.load(f)
    p["design"]["machine"] = MACHINE
    p["design"]["hoop"] = hoop("rect_240x300")
    p["design"].pop("rotation", None)
    with open(start, "w", encoding="utf-8", newline="\n") as f:
        json.dump(p, f)


def project(name, threads, objects):
    design = {"name": name, "threads": [{"id": n, "name": t, "color": c} for n, (t, c) in enumerate(threads)],
              "objects": [], "hoop": hoop("round_150"), "machine": MACHINE}
    for n, (thread, kind, group) in enumerate(objects):
        o = {"id": n + 1, "thread": thread, "kind": kind}
        if group:
            o["group"] = group
        design["objects"].append(o)
    return {"format": "emb-project", "version": 1, "design": design}


def output(start, folder):
    """The DST file, the worksheet and the picture. Returns the numbers."""
    kit17.run(["output", start, "--dir", folder, "--machine", MACHINE, "--format", "dst", "--worksheet", "--picture"])
    text = kit17.run(["stitch", start, "--machine", MACHINE])
    num = lambda key: int(re.search(r"^%s: ([0-9]+)" % key, text, flags=re.M).group(1))
    m = re.search(r"size ([0-9.]+) x ([0-9.]+) mm", text)
    return {"stitches": num("stitches"), "trims": num("trims"), "colors": num("colors"),
            "size": "%.0f x %.0f mm" % (float(m.group(1)), float(m.group(2)))}


def tool(name, folder):
    done = subprocess.run([sys.executable, os.path.join(TOOLS, name), folder], capture_output=True, text=True)
    if done.returncode != 0:
        sys.exit("%s: %s" % (name, done.stderr.strip() or done.stdout.strip()))


def main():
    if any(a.startswith("-") for a in sys.argv[1:]):
        sys.exit("use: python tools/make-sewout-kit-tajima.py [<folder>]")
    kit = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "out", "tajima-sewout"))
    if os.path.exists(kit) and not os.path.isdir(kit):
        sys.exit("%s is not a folder" % kit)
    if os.path.isdir(kit) and os.listdir(kit):
        sys.exit("%s has files already: give a new folder" % kit)
    if not os.path.isfile(kit17.EXE):
        sys.exit("build emb-cli first: cargo build --release -p emb-cli")
    os.makedirs(kit, exist_ok=True)
    tool("make-sewout-kit-p26.py", os.path.join(kit, "1-machine"))
    print("made 1-machine")
    tool("make-sewout-kit-p29.py", os.path.join(kit, "2-applique"))
    print("made 2-applique")
    work = tempfile.mkdtemp(prefix="emb-kit-")
    rows = {}
    folder = os.path.join(kit, "3-decorative")
    os.makedirs(folder)
    rows["decorative"] = []
    for name, what, threads, objects in DECORATIVE:
        start = os.path.join(work, name + ".embproj")
        with open(start, "w", encoding="utf-8", newline="\n") as f:
            json.dump(project(name, threads, objects), f)
        rows["decorative"].append(kit17.row(name, what, output(start, folder)))
        print("made 3-decorative/%s" % name)
    folder = os.path.join(kit, "4-fonts")
    os.makedirs(folder)
    rows["fonts"] = []
    fonts = os.path.join(work, "fonts")
    for package in PACKAGES:
        with zipfile.ZipFile(os.path.join(ROOT, "data", "font-packages", "shokujodx-fonts-%s.zip" % package)) as z:
            for n in z.namelist():
                if n.endswith(".embfont"):
                    os.makedirs(fonts, exist_ok=True)
                    with open(os.path.join(fonts, os.path.basename(n)), "wb") as f:
                        f.write(z.read(n))
    for name, font, size, text, what in FONTS:
        start = os.path.join(work, name + ".embproj")
        kit17.run(["font-sheet", os.path.join(fonts, font + ".embfont"), start, "--sizes", size, "--text", text])
        for_the_tajima(start)
        rows["fonts"].append(kit17.row(name, what, output(start, folder)))
        print("made 4-fonts/%s" % name)
    # The kit of P25 is for the Topaz: its projects get a hoop of the Tajima.
    p25 = os.path.join(work, "p25")
    tool("make-sewout-kit-p25.py", p25)
    folder = os.path.join(kit, "5-stitch-control")
    os.makedirs(folder)
    for part in ["patches", "swatches"]:
        for n in sorted(os.listdir(os.path.join(p25, part))):
            if n.endswith(".embproj"):
                start = os.path.join(p25, part, n)
                for_the_tajima(start)
                output(start, folder)
    shutil.copyfile(os.path.join(p25, "CHECKLIST.md"), os.path.join(folder, "CHECKLIST.md"))
    print("made 5-stitch-control")
    shutil.rmtree(work, ignore_errors=True)
    text = CHECKLIST.replace("{date}", datetime.date.today().isoformat())
    for key, lines in rows.items():
        text = text.replace("{%s}" % key, kit17.HEAD + "\n" + "\n".join(lines))
    with open(os.path.join(kit, "CHECKLIST.md"), "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    print("wrote %s" % kit)


CHECKLIST = """# Sew-out kit for the Tajima TMEX-C1201

Made on {date} by `tools/make-sewout-kit-tajima.py`. All files are DST. Use a
medium woven fabric with a cut-away stabilizer, and thread that you see well.
Each design has a worksheet (PDF) and a picture (PNG) beside it.

Sew the folders in their order. Folders 1 and 2 are the important ones: only
a machine can answer them. If you have little time, stop after folder 2.

| Folder | What it tests | Hoop |
| --- | --- | --- |
| `1-machine` | Stops, trims and color changes inside an object, empty stitches, needle out | round 120 mm or larger |
| `2-applique` | The frame goes out so that you can place and cut the fabric, and comes back; five covers | round 120 mm or larger |
| `3-decorative` | Blends, even density, the hand look, a jagged edge, a cord | round 150 mm or larger |
| `4-fonts` | The special fonts | 240 x 300 mm |
| `5-stitch-control` | The stitch settings, with test swatches | 240 x 300 mm |

**A DST file has no thread colors.** Set the needle of each step from the
worksheet. A stop and a color change are the same code: for a stop, give the
next step the same needle. Set the machine so that it waits at each color
change.

## 1 and 2

Each folder has its own `CHECKLIST.md` with what to look at.
**In `2-applique` make a trace first:** the needle goes 45 mm behind the
middle of the hoop.

## 3-decorative

{decorative}

1. **01BLEND**: the colors go into each other with no stripe, no bare fabric
   and no thick place where two colors meet.
2. **02EVEN**: is the middle of the right oval as flat as its edge? Compare it
   with the left one.
3. **03HAND**: does it look sewn by hand, and not like a fault? The right side
   of the column is jagged, the left side is straight.
4. **04CORD**: after the first run the machine stops. Lay a cord of 2 mm on
   the line, and hold its end. The zigzag goes over the cord and never through
   it. Sew it slowly. With no cord, sew it to see the width only.

## 4-fonts

{fonts}

1. **01OUTLN**: the lines close, and small inner shapes stay open.
2. **02TWOCOL** and **03SHADOW**: no fabric shows between the letter and its
   edge or shadow.
3. **04APPLIQ**: have a piece of cotton of 60 x 60 mm ready. The machine stops
   to place it and to cut it. The frame does not go out in this file.
4. **05FOAM**: the machine sews the name of the font and stops. Then put 3 mm
   foam on the fabric and start again. The needle must cut the foam at the
   ends of the letters, and no foam shows when you tear it away.

## 5-stitch-control

Its own `CHECKLIST.md` has what to look at (it names the Topaz and the VP3
files: here all are DST files for the Tajima, in one folder).

## What to send back

For each file: good, or what is wrong, with a photo from above. For
`2-applique` also the largest error of the place after the frame came back, in
mm. A short note is enough, for example "2-applique 01FRAME: good, 0.2 mm".
"""


if __name__ == "__main__":
    main()
