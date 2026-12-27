# Makes the sew-out kit of phase P29 (docs/design/p29-plan.md, ADR 0303 and
# 0304): small DST files for a Tajima machine with the frame out at the stops
# of an applique and with each kind of cover, with a worksheet and a picture
# of each one, and a checklist.
#
# The objects come from the corpus design applique-steps
# (crates/emb-cli/src/corpus.rs): each file has the objects whose names start
# with its number.
#
# Use:  python tools/make-sewout-kit-p29.py [<folder>]
#       (the folder: out/p29-sewout if not given; build emb-cli first:
#       cargo build --release -p emb-cli)
#       A folder that has files is refused: they can have the answers of a
#       sew-out. Give a new folder then.

import datetime
import importlib.util
import os
import re
import shutil
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# The helpers of the kit of P17.
_spec = importlib.util.spec_from_file_location("kit17", os.path.join(ROOT, "tools", "make-sewout-kit.py"))
kit17 = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(kit17)

MACHINE = "tajima_tmex_c1201"
# The needle never goes farther than this from the middle of the hoop, in
# units of a DST file (0.1 mm): the round 120 mm hoop has a radius of 60 mm.
REACH = 460

# The files: the number, the name (at most 8 letters, for old machines), and
# what the machine must do.
FILES = [
    ("1", "01FRAME", "Satin cover; the frame goes out before the two stops"),
    ("2", "02CUT", "Placement line 1.5 mm outside, cutting line, E stitch; the frame goes out"),
    ("3", "03BLANK", "Blanket stitch, usual stops"),
    ("4", "04ZIGZAG", "Zigzag cover, usual stops"),
    ("5", "05RAISED", "Raised satin cover, usual stops"),
    ("6", "06COLOR", "The frame goes out at a color change, then at a stop"),
]

# Keeps the objects whose names start with `number`, in the middle of the hoop.
SCRIPT = """//! One Test
//! Keeps the objects of one test.
//! input number: 1.0 "The number"
let keep = [];
for id in objects() {
    if name(id).starts_with(input.number.to_int().to_string()) { keep.push(id); } else { remove(id); }
}
let x0 = 1000.0; let x1 = -1000.0;
let y0 = 1000.0; let y1 = -1000.0;
for id in keep {
    let s = size(id);
    if s.x < x0 { x0 = s.x; }
    if s.x + s.width > x1 { x1 = s.x + s.width; }
    if s.y < y0 { y0 = s.y; }
    if s.y + s.height > y1 { y1 = s.y + s.height; }
}
move_objects(keep, 0.0 - (x0 + x1) / 2.0, 0.0 - (y0 + y1) / 2.0);
"""


def main():
    if any(a.startswith("-") for a in sys.argv[1:]):
        sys.exit("use: python tools/make-sewout-kit-p29.py [<folder>]")
    kit = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "out", "p29-sewout"))
    if os.path.exists(kit) and not os.path.isdir(kit):
        sys.exit("%s is not a folder" % kit)
    # Nothing of the user goes, whatever its name.
    if os.path.isdir(kit) and os.listdir(kit):
        sys.exit("%s has files already: give a new folder" % kit)
    if not os.path.isfile(kit17.EXE):
        sys.exit("build emb-cli first: cargo build --release -p emb-cli")
    work = tempfile.mkdtemp(prefix="emb-kit-")
    corpus = os.path.join(work, "corpus")
    os.makedirs(corpus)
    kit17.run(["corpus", corpus])
    script = os.path.join(work, "one-test.rhai")
    with open(script, "w", encoding="utf-8", newline="\n") as f:
        f.write(SCRIPT)
    os.makedirs(kit, exist_ok=True)
    rows = []
    for number, name, what in FILES:
        start = os.path.join(work, name + ".embproj")
        shutil.copyfile(os.path.join(corpus, "applique-steps.embproj"), start)
        done = os.path.join(work, "done")
        kit17.run(["script", script, start, "--set", "number=" + number, "--out", done])
        project = os.path.join(done, name + ".embproj")
        kit17.run(["output", project, "--dir", kit, "--machine", MACHINE, "--format", "dst",
                   "--worksheet", "--picture"])
        with open(os.path.join(kit, name + ".dst"), "rb") as f:
            head = f.read(200).decode("latin-1")
        reach = max(int(v) for v in re.findall(r"[+-][XY]:\s*(\d+)", head))
        if reach > REACH:
            sys.exit("%s goes %.1f mm from the middle: too far for the hoop of the checklist" % (name, reach / 10))
        rows.append("| `%s.dst` | %s |" % (name, what))
        print("made %s" % name)
    shutil.rmtree(work, ignore_errors=True)

    lines = CHECKLIST.replace("{date}", datetime.date.today().isoformat())
    lines = lines.replace("{rows}", "| File | What |\n| --- | --- |\n" + "\n".join(rows))
    with open(os.path.join(kit, "CHECKLIST.md"), "w", encoding="utf-8", newline="\n") as f:
        f.write(lines)
    print("wrote %s: %d files" % (kit, len(rows)))


CHECKLIST = """# P29 sew-out kit: checklist

Made on {date} by `tools/make-sewout-kit-p29.py`. Machine: Tajima
TMEX-C1201 (DST files from USB). Each file is about 20 x 22 mm. Sew them on
medium woven fabric with a cut-away stabilizer. Have six pieces of cotton of
40 x 40 mm ready, and small scissors.

The exit test of P29 Milestone 4: the machine moves the frame out before each
stop, stays inside the hoop, and goes back to the exact place.

{rows}

## Before you start

- **Use the round 120 mm hoop or a larger one, with the design in its
  middle.** In files 1, 2 and 6 the needle goes to a place 45 mm behind the
  middle of the hoop. In a smaller hoop it would touch the frame.
- Make a trace (the contour function of the machine) of `01FRAME` first. The
  trace must stay inside the hoop.
- A DST file has one code for a stop and for a color change. In the color
  order of the machine, give all the steps of the files 1 to 5 the same
  needle. In `06COLOR`, the second and the third step have the second needle.
- Set the machine so that it stops at each color change (no automatic start).
- If your machine has its own frame-out function, switch it off.

## What to look at

1. **01FRAME**: after the placement line the machine trims and the frame
   comes to you, then the machine stops. Put the fabric on and start: the
   tack-down is exactly 0.5 mm inside the placement line. Then the same for
   the stop to cut. Is the frame far enough out to cut well?
2. **02CUT**: the placement line shows round the piece of fabric. The next
   line is the cutting line: cut along it. The tack-down holds the edge, and
   the prongs of the E stitch go into the fabric. There is no other stop.
3. **03BLANK**: the thread of each part lies side by side, not in a lump.
   In 02CUT and 03BLANK the line of the cover is 1 mm outside the outline
   (the standard of the program). Is that right for fabric that you cut by
   hand, or must it be nearer to the edge? Write the distance that you want.
4. **04ZIGZAG**: the stitches turn into the corners, with no hole at the
   point.
5. **05RAISED**: the border stands up, and no lower satin shows at its sides.
6. **06COLOR**: at the color change the frame is out already when the machine
   stops. After the start, the second color begins at the exact place.

For each file with a frame-out, measure the largest error of the place after
the way back, in mm. Write the answers in the session or in a file next to
this one, with photos if you can.
"""


if __name__ == "__main__":
    main()
