# Makes the sew-out kit of phase P22, Milestones 3 and 4
# (docs/design/p22-plan.md, ADR 0170 and ADR 0171): sheets of test
# swatches of the satin lean and of the overlap of bands, with the files
# for the machine, a worksheet and a picture of each one, and a checklist.
#
# The swatches are made from the corpus design satin-lean-bands (its
# column with no lean, and its column of three bands) by `emb-cli swatch`,
# as Design > Output > Test Swatches makes them in the program.
#
# In the kit:
#   lean/       the column at a lean of 0, 5, 10 and 15 degrees
#   bands/      the column of three bands at an overlap of 0, 0.2, 0.4
#               and 0.6 mm
#   CHECKLIST.md
#
# Use:  python tools/make-sewout-kit-p22.py [<folder>]
#       (the folder: out/p22-sewout if not given; build emb-cli first:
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

# The sheets: the group, the name, the setting, the values, the objects of
# the corpus design (1: the column with no lean; 4 to 6: the three bands),
# and what the sheet has.
SHEETS = [
    ("lean", "satin-lean", "lean", "0", "15", "1", "A satin column at a lean of 0, 5, 10 and 15 degrees"),
    ("bands", "band-overlap", "band-overlap", "0", "0.6", "4,5,6",
     "A column of three bands at an overlap of 0, 0.2, 0.4 and 0.6 mm"),
]
COPIES = "4"


def main():
    kit = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "out", "p22-sewout"))
    if not os.path.isfile(kit17.EXE):
        sys.exit("build emb-cli first: cargo build --release -p emb-cli")
    work = tempfile.mkdtemp(prefix="emb-kit-")
    corpus = os.path.join(work, "corpus")
    os.makedirs(corpus)
    kit17.run(["corpus", corpus])
    start = os.path.join(corpus, "satin-lean-bands.embproj")
    rows = []
    for group, name, setting, low, high, objects, what in SHEETS:
        folder = os.path.join(kit, group)
        os.makedirs(folder, exist_ok=True)
        project = os.path.join(work, name + ".embproj")
        kit17.run(["swatch", start, project, "--setting", setting, "--from", low, "--to", high,
                   "--copies", COPIES, "--objects", objects])
        rows.append(kit17.row(name, what, kit17.output(project, folder)))
        print("made %s/%s" % (group, name))
    shutil.rmtree(work, ignore_errors=True)

    lines = CHECKLIST.replace("{date}", datetime.date.today().isoformat())
    lines = lines.replace("{rows}", kit17.HEAD + "\n" + "\n".join(rows))
    with open(os.path.join(kit, "CHECKLIST.md"), "w", encoding="utf-8", newline="\n") as f:
        f.write(lines)
    print("wrote %s: %d designs" % (kit, len(rows)))


CHECKLIST = """# P22 sew-out kit: checklist

Made on {date} by `tools/make-sewout-kit-p22.py`. Machine: Husqvarna
Viking Topaz 20 (the `.vp3` files; DST files too), hoop 260 x 200 mm.
Sew each sheet two times: on a knit (a T-shirt or a polo) and on a medium
woven fabric, each with the stabilizer that you use for that fabric.

The exit tests of P22 Milestones 3 and 4: a sheet of test swatches sews
with its copies, steps and labels; the lean and the bands look good on a
knit and on a woven fabric.

{rows}

## What to look at

1. **The sheet** (Milestone 3): each copy has its value sewn under it,
   and the values go up in equal steps. Can you read the labels?
2. **The lean on a knit**: do the square stitches (0 degrees) sink
   between the rows of the knit? From which lean do the stitches stay on
   top? Is 15 degrees too much as a look?
3. **The lean on a woven fabric**: is there a difference between the
   copies, other than the look?
4. **The ends of a leaned column**: the stitches fan from the corners.
   Is there a gap or a lump at an end?
5. **The bands**: at an overlap of 0 mm, does fabric show between two
   bands? At 0.6 mm, is there a ridge where two bands overlap? Which
   overlap looks best? The program uses 0.3 mm when you make bands.

Write the answers in the session or in a file next to this one, with
photos if you can.
"""


if __name__ == "__main__":
    main()
