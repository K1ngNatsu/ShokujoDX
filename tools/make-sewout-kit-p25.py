# Makes the sew-out kit of phase P25, Milestone 7 (docs/design/p25-plan.md,
# ADR 0263): the corpus design stitch-control with one patch for each new
# setting, and sheets of test swatches of the settings with a number, with
# the files for the machine, a worksheet and a picture of each one, and a
# checklist.
#
# The swatches are made from patches of the corpus design by `emb-cli
# swatch`, as Output > Print > Test Swatches makes them in the program.
#
# In the kit:
#   patches/    all the patches in one design
#   swatches/   a sheet for each setting
#   CHECKLIST.md
#
# Use:  python tools/make-sewout-kit-p25.py [<folder>]
#       (the folder: out/p25-sewout if not given; build emb-cli first:
#       cargo build --release -p emb-cli)

import datetime
import importlib.util
import os
import shutil
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# The helpers of the kit of P17.
_spec = importlib.util.spec_from_file_location("kit17", os.path.join(ROOT, "tools", "make-sewout-kit.py"))
kit17 = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(kit17)

# The sheets: the name, the setting, the first and the last value, the
# number of copies, the object of the corpus design (its number in
# `corpus.rs`, function `stitch_control`), and what the sheet has.
SHEETS = [
    ("curve-gap", "distance-from-the-curve", "0", "0.3", "4", "3",
     "A run round a small curve at most 0 (off), 0.1, 0.2 and 0.3 mm from its line"),
    ("random-rows", "random-rows", "0", "90", "4", "8", "A fill with 0, 30, 60 and 90 % of random"),
    ("pull-percent", "pull-in-percent", "0", "6", "4", "8", "A fill with a pull of 0, 2, 4 and 6 % of the row"),
    ("thread-spacing", "spacing-for-the-thread", "80", "140", "4", "19",
     "A column at 80, 100, 120 and 140 % of its spacing"),
    ("short-stitches", "short-stitches", "5", "35", "4", "19",
     "A bent column with short stitches that are 5, 15, 25 and 35 % shorter"),
    ("longest-point", "longest-point", "1", "4", "4", "22", "A sharp corner with a point of 1, 2, 3 and 4 half widths"),
    ("corner-overlap", "corner-overlap", "0", "120", "4", "25", "A lap corner with an overlap of 0, 40, 80 and 120 %"),
    ("part-overlap", "overlap-of-the-parts", "0", "1.5", "4", "26",
     "A satin fill with a hole; its parts overlap by 0, 0.5, 1 and 1.5 mm"),
]


def main():
    kit = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "out", "p25-sewout"))
    if not os.path.isfile(kit17.EXE):
        sys.exit("build emb-cli first: cargo build --release -p emb-cli")
    work = tempfile.mkdtemp(prefix="emb-kit-")
    corpus = os.path.join(work, "corpus")
    os.makedirs(corpus)
    kit17.run(["corpus", corpus])
    start = os.path.join(corpus, "stitch-control.embproj")
    folder = os.path.join(kit, "patches")
    os.makedirs(folder, exist_ok=True)
    rows = [kit17.row("stitch-control", "One patch for each setting of P25", kit17.output(start, folder))]
    folder = os.path.join(kit, "swatches")
    os.makedirs(folder, exist_ok=True)
    for name, setting, low, high, copies, objects, what in SHEETS:
        project = os.path.join(work, name + ".embproj")
        kit17.run(["swatch", start, project, "--setting", setting, "--from", low, "--to", high,
                   "--copies", copies, "--objects", objects])
        rows.append(kit17.row(name, what, kit17.output(project, folder)))
        print("made swatches/%s" % name)
    shutil.rmtree(work, ignore_errors=True)

    lines = CHECKLIST.replace("{date}", datetime.date.today().isoformat())
    lines = lines.replace("{rows}", kit17.HEAD + "\n" + "\n".join(rows))
    with open(os.path.join(kit, "CHECKLIST.md"), "w", encoding="utf-8", newline="\n") as f:
        f.write(lines)
    print("wrote %s: %d designs" % (kit, len(rows)))


CHECKLIST = """# P25 sew-out kit: checklist

Made on {date} by `tools/make-sewout-kit-p25.py`. Machine: Husqvarna
Viking Topaz 20 (the `.vp3` files; DST files too), hoop 260 x 200 mm.
Sew on a medium woven fabric with the stabilizer that you use for it. The
sheet part-overlap is also good to sew on a knit.

The exit test of P25 Milestone 7: each setting shows the effect that its
name says, with no hole, lump or travel on top of the stitches.

{rows}

## What to look at

1. **patches**, first row (runs): the second of each pair stays nearer to
   its curve. The sculpture run has thick and thin parts.
2. **patches**, the fills: the offset patterns make their lines; the random
   fill has no lines; the slanted and the staggered ends look softer than
   the square ends.
3. **patches**, the columns: does the column with 3 repeats sew with no
   thread break? Is it too stiff?
4. **patches**, the corners: is a corner open? Is there a lump?
5. **patches**, the last two: the travel between the squares has stitches of
   5 mm. Do the long lock stitches of the two lines hold?
6. **swatches**: each copy has its value under it. Which value looks best?
   The program uses 0 (off), 0 %, 0 %, 100 %, 15 %, 2, 50 % and 0 mm.

Write the answers in the session or in a file next to this one, with
photos if you can.
"""


if __name__ == "__main__":
    main()
