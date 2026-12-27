# Makes the sew-out kit of phase P26, Milestone 2 (docs/design/p26-plan.md,
# ADR 0282): small DST files for a Tajima machine, one for each machine
# function at a stitch, with a worksheet and a picture of each one, and a
# checklist.
#
# The objects come from the corpus design stitch-functions
# (crates/emb-cli/src/corpus.rs): each file has the objects whose names start
# with its number.
#
# Use:  python tools/make-sewout-kit-p26.py [<folder>]
#       (the folder: out/p26-sewout if not given; build emb-cli first:
#       cargo build --release -p emb-cli)
#       A folder that has files of these names already is refused: they can
#       have the answers of a sew-out. Give a new folder then.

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

MACHINE = "tajima_tmex_c1201"

# The files: the number, the name (at most 8 letters, for old machines), and
# what the machine must do.
FILES = [
    ("1", "01STOP", "A fill with a stop in its middle"),
    ("2", "02COLOR", "A satin column that changes its color in the middle"),
    ("3", "03TRIM", "A line with a trim in the middle"),
    ("4", "04ESTI", "A line with 1, 3 and 6 empty stitches"),
    ("5", "05EJMP", "A line with 1, 2 and 5 empty jumps"),
    ("6", "06NOUT", "A line with the needle out over 16 mm"),
    ("7", "07PATH", "Two squares; the frame goes round a corner between them with the needle out"),
]

# Keeps the objects whose names start with `number`, in the middle of the hoop.
SCRIPT = """//! One Test
//! Keeps the objects of one test.
//! input number: 1.0 "The number"
let keep = [];
for id in objects() {
    if name(id).starts_with(input.number.to_int().to_string()) { keep.push(id); } else { remove(id); }
}
let y0 = 1000.0;
let y1 = -1000.0;
for id in keep {
    let s = size(id);
    if s.y < y0 { y0 = s.y; }
    if s.y + s.height > y1 { y1 = s.y + s.height; }
}
move_objects(keep, 0.0, 0.0 - (y0 + y1) / 2.0);
"""


def main():
    kit = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "out", "p26-sewout"))
    # Nothing of the user goes: neither a checklist with answers nor a file of
    # the same name.
    names = tuple(name.lower() for _, name, _ in FILES) + ("checklist",)
    there = [f for f in (os.listdir(kit) if os.path.isdir(kit) else []) if f.lower().startswith(names)]
    if os.path.exists(kit) and not os.path.isdir(kit):
        sys.exit("%s is not a folder" % kit)
    if there:
        sys.exit("%s has files of a kit already (%s): give a new folder" % (kit, ", ".join(sorted(there)[:3])))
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
        shutil.copyfile(os.path.join(corpus, "stitch-functions.embproj"), start)
        done = os.path.join(work, "done")
        kit17.run(["script", script, start, "--set", "number=" + number, "--out", done])
        project = os.path.join(done, name + ".embproj")
        kit17.run(["output", project, "--dir", kit, "--machine", MACHINE, "--format", "dst",
                   "--worksheet", "--picture"])
        rows.append("| `%s.dst` | %s |" % (name, what))
        print("made %s" % name)
    shutil.rmtree(work, ignore_errors=True)

    lines = CHECKLIST.replace("{date}", datetime.date.today().isoformat())
    lines = lines.replace("{rows}", "| File | What |\n| --- | --- |\n" + "\n".join(rows))
    with open(os.path.join(kit, "CHECKLIST.md"), "w", encoding="utf-8", newline="\n") as f:
        f.write(lines)
    print("wrote %s: %d files" % (kit, len(rows)))


CHECKLIST = """# P26 sew-out kit: checklist

Made on {date} by `tools/make-sewout-kit-p26.py`. Machine: Tajima
TMEX-C1201 (DST files from USB). Each file is at most 40 x 20 mm: sew them on
one piece of medium woven fabric with a cut-away stabilizer, in the round 120
hoop or a larger one. Use thread that you see well.

The exit test of P26 Milestone 2: the machine runs each file as planned.

{rows}

## Before you start

- A DST file has one code for a stop and for a color change. In the color
  order of the machine, give both steps of `01STOP` the same needle, and the
  two steps of `02COLOR` two needles.
- Write down how the machine is set to trim: "jump convert" or the number of
  jumps that make a trim (often 3), and if automatic trim is on.

## What to look at

1. **01STOP**: the machine stops in the middle of the fill. After the start
   it goes on at the same needle hole, with no gap and no lump. Is the thread
   still in the fabric (no trim)?
2. **02COLOR**: the second half has the second color. The two halves touch.
3. **03TRIM**: the machine trims in the middle of the line and goes on at the
   same place. The lock stitches hold on both sides.
4. **04ESTI**: at three places the needle goes 1, 3 and 6 more times in the
   same hole. Is there a knot or a thread break at 6?
5. **05EJMP**: at the first two places (1 and 2 empty jumps) the machine goes
   on. At the third (5 empty jumps): does it trim? Write what it does at each
   place.
6. **06NOUT**: over the middle 16 mm the needle does not go in, and the
   thread lies loose on top, or the machine trims it (it sees jumps in a
   row). Write which of the two. The lock stitches hold on both sides.
7. **07PATH**: after the first square the machine trims. The design moves up,
   across and down again (round a corner, not straight), and then it sews the
   second square.

Write the answers in the session or in a file next to this one, with
photos if you can.
"""


if __name__ == "__main__":
    main()
