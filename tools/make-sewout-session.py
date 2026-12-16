# Makes the folder of one sew-out session: the designs of the sew-out
# kits that are still needed (docs/design/open-work.md, section 2), with a
# number in the order to sew them, and a short list with what to look at.
# Copy the folder to a USB stick: the Topaz 20 reads the .vp3 files, the
# Tajima the .dst files.
#
# Make the kits first (python tools/make-sewout-kit.py, then -p21.py and
# -p22.py; -p20.py and -p23.py for the designs in later/).
#
# Use:  python tools/make-sewout-session.py [<folder>]
#       (the folder: out/topaz20-sewout-<date> if not given)

import datetime
import os
import re
import shutil
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "out")

TUNED_SMALL = [
    "block-sans", "friendly-serif", "pacifico", "varsity", "vintage-script",
    "atkinson-hyperlegible", "bebas-neue", "soft-round", "geo-slab", "brush-hand",
]
# The needed designs: the kit, the folder in the kit, the design, and what
# to look at.
NEEDED = (
    [("p21-sewout", "tuned", "%s small" % f,
      "The smallest size: no thread break, no hole, easy to read. Is the smallest size too small?")
     for f in TUNED_SMALL]
    + [("p17-sewout", "large", "%s switch" % f,
        "Satin at its largest size, then fill letters 15 % larger. Are the long satin stitches loose? Which looks better?")
       for f in ["block-sans", "poster-bold", "pacifico"]]
    + [
        ("p17-sewout", "fill", "embroidery-fonts-8",
         "The ten fill fonts at their smallest size. Which edges are too rough to use?"),
        ("p17-sewout", "fill", "slab-heavy-fill large",
         "A fill letter at 100 mm: flat, with no puckers, and the edge where the worksheet shows it?"),
        ("p22-sewout", "lean", "satin-lean",
         "Sew it on a knit and on a woven fabric. From which lean do the stitches stay on top of the knit?"),
        ("p22-sewout", "bands", "band-overlap",
         "Sew it on a knit and on a woven fabric. A gap at 0 mm? A ridge at 0.6 mm? Which overlap is best?"),
    ]
)
# The designs to sew only when the owner wants to choose by eye.
LATER = [
    ("p20-sewout", "sheet-25mm", "sheet-25mm",
     "Kanji crossings: which stroke goes through? Lumps or gaps?"),
    ("p20-sewout", "noto-sans-jp-20mm", "noto-sans-jp-20mm", "Which of the two Japanese fonts looks better?"),
    ("p20-sewout", "zen-maru-gothic-20mm", "zen-maru-gothic-20mm", "Which of the two Japanese fonts looks better?"),
    ("p17-sewout", "content", "content-families", "Do the pattern fills and stamps show at arm's length?"),
    ("p17-sewout", "content", "content-clipart", "Clean borders and flat fills? Many thread changes."),
    ("p23-sewout", "logo", "lettering-from-shapes", "Lettering from shapes: clean columns, dots and accents?"),
]
# The files of a design in a kit: the machine files, the picture and the
# worksheet.
EXTS = [".vp3", ".dst", ".png", " worksheet.pdf"]


def numbers(kit):
    """The rows of the checklist of a kit: design -> (size, stitches)."""
    path = os.path.join(OUT, kit, "CHECKLIST.md")
    rows = {}
    with open(path, encoding="utf-8") as f:
        for line in f:
            m = re.match(r"\| `([^`]+)` \| .* \| ([0-9]+ x [0-9]+ mm) \| ([0-9]+) \|", line)
            if m:
                rows[m.group(1)] = (m.group(2), int(m.group(3)))
    return rows


def copy(items, folder, first):
    lines = []
    for i, (kit, group, name, look) in enumerate(items, start=first):
        src = os.path.join(OUT, kit, group)
        made = [e for e in EXTS if os.path.isfile(os.path.join(src, name + e))]
        if ".vp3" not in made:
            sys.exit("no %s in %s: make the kit first" % (name, src))
        os.makedirs(folder, exist_ok=True)
        for e in made:
            shutil.copyfile(os.path.join(src, name + e), os.path.join(folder, "%02d %s%s" % (i, name, e)))
        size, stitches = numbers(kit).get(name, ("?", 0))
        lines.append("| %02d | `%s` | %s | %s | %s |" % (i, name, size, "{:,}".format(stitches), look))
    return lines


def main():
    date = datetime.date.today().isoformat()
    folder = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(OUT, "topaz20-sewout-" + date))
    # A folder of an earlier run is made again; another folder stays.
    if os.path.isdir(folder) and os.listdir(folder):
        readme = os.path.join(folder, "README.md")
        with open(readme, encoding="utf-8") if os.path.isfile(readme) else open(os.devnull) as f:
            if not f.readline().startswith("# Sew-out session"):
                sys.exit("%s is not empty and is not a session folder: give another folder" % folder)
        shutil.rmtree(folder)
    needed = copy(NEEDED, folder, 1)
    later = copy(LATER, os.path.join(folder, "later"), len(NEEDED) + 1)
    head = "| No. | Design | Size | Stitches | What to look at |\n| --- | --- | --- | --- | --- |"
    text = README.format(date=date, needed=head + "\n" + "\n".join(needed), later=head + "\n" + "\n".join(later))
    with open(os.path.join(folder, "README.md"), "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    print("wrote %s: %d needed designs, %d later" % (folder, len(needed), len(later)))


README = """# Sew-out session for the Topaz 20

Made on {date} by `tools/make-sewout-session.py` from the sew-out kits in
`out`. Each design has a `.vp3` file for the Topaz 20, a `.dst` file for
the Tajima, a worksheet (PDF) and a picture (PNG). Sew in the order of
the numbers, on a medium woven fabric with a tear-away stabilizer, if the
list does not say another fabric. The hoop is 260 x 200 mm.

These are only the sew-outs that the 3D view cannot replace: thin
strokes, long stitches, large fills and knits. The full checks of each
design are in the `CHECKLIST.md` of its kit.

## Needed

{needed}

## Later, if you want to choose by eye (`later/`)

{later}

Send a photo of each sewn design, with the answers.
"""


if __name__ == "__main__":
    main()
