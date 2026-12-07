# Makes the sew-out kit of phase P23 (lettering from shapes,
# docs/design/p23-plan.md, ADR 0182): the text of a logo as shapes with no
# font, sewn by the lettering engine, with the files for the machine, a
# worksheet and a picture of each design, and a checklist.
#
# In the kit:
#   logo/     the corpus design lettering-from-shapes: a name with an
#             accent and the dots of its letters, and a line of small text
#             under it, as lettering from shapes
#   compare/  the four fonts of the letter fault bench at 25 mm: on each
#             sheet, the first line is lettering of the TrueType font and
#             the second line is lettering from the same outlines
#             (emb-cli shapes-sheet)
#   try/      the outlines of the texts of compare/ and of the logo as SVG
#             files, to try Lettering from Shapes in the program
#   CHECKLIST.md
#
# Use:  python tools/make-sewout-kit-p23.py [<folder>]
#       (the folder: out/p23-sewout if not given; build emb-cli first:
#       cargo build --release -p emb-cli)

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

# The texts of a sheet: the first that fits the hoop at 25 mm.
TEXTS = ["Hamburgefonstiv 2026", "Hamburgefons 26", "Hamburg 26", "Hambug 26", "Hamug 26"]
# The fonts of the letter fault bench (emb_cli::letter_faults::FONTS): the
# bundled TrueType font, its style, and the texts of its sheet.
COMPARE = [
    ("Lato", "Bold", TEXTS),
    ("Anton", "Regular", TEXTS),
    ("Pacifico", "Regular", TEXTS),
    ("Graduate", "Regular", TEXTS),
]
CAP_MM = 25
# The width of a sheet in the hoop of 260 x 200 mm (the width is across
# the machine), with some space.
MAX_WIDTH = 185.0


def width(project):
    text = kit17.run(["stitch", project, "--machine", kit17.MACHINE])
    return float(re.search(r"size ([0-9.]+) x ([0-9.]+) mm", text).group(1))


def main():
    kit = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "out", "p23-sewout"))
    if not os.path.isfile(kit17.EXE):
        sys.exit("build emb-cli first: cargo build --release -p emb-cli")
    work = tempfile.mkdtemp(prefix="emb-kit-")
    rows = {"logo": [], "compare": []}
    tries = []
    os.makedirs(os.path.join(kit, "try"), exist_ok=True)

    def make(group, name, what, project):
        folder = os.path.join(kit, group)
        os.makedirs(folder, exist_ok=True)
        named = os.path.join(work, name + ".embproj")
        if project != named:
            shutil.copyfile(project, named)
        rows[group].append(kit17.row(name, what, kit17.output(named, folder)))
        print("made %s/%s" % (group, name))

    corpus = os.path.join(work, "corpus")
    os.makedirs(corpus)
    kit17.run(["corpus", corpus])
    make(
        "logo",
        "lettering-from-shapes",
        '"Café Lumière" (Poppins Bold outlines, 14 mm) and "est. 2026" (Lato Bold outlines, 6 mm)',
        os.path.join(corpus, "lettering-from-shapes.embproj"),
    )
    logo_svg = os.path.join(kit, "try", "cafe-lumiere.svg")
    kit17.run(["shapes-sheet", "Poppins", os.path.join(work, "logo.embproj"), "--style", "Bold",
               "--text", "Café Lumière", "--sizes", "14", "--outlines", logo_svg])
    tries.append("`try/cafe-lumiere.svg`: the name of the logo design")

    for family, style, texts in COMPARE:
        slug = family.lower()
        project = os.path.join(work, "%s shapes.embproj" % slug)
        svg = os.path.join(kit, "try", "%s.svg" % slug)
        for text in texts:
            kit17.run(["shapes-sheet", family, project, "--style", style, "--text", text,
                       "--sizes", str(CAP_MM), "--outlines", svg])
            w = width(project)
            if w <= MAX_WIDTH:
                break
        else:
            print("%s: no text fits the hoop; the last one is used" % family)
        what = '%s %s at %d mm: "%s" as lettering of the font (navy), then as lettering from shapes (red)' % (
            family, style, CAP_MM, text)
        print('%s: "%s", %.0f mm wide' % (family, text, w))
        make("compare", "%s shapes" % slug, what, project)
        tries.append('`try/%s.svg`: "%s" in %s %s' % (slug, text, family, style))
    shutil.rmtree(work, ignore_errors=True)

    lines = CHECKLIST.replace("{date}", datetime.date.today().isoformat())
    for group, table in rows.items():
        lines = lines.replace("{%s}" % group, kit17.HEAD + "\n" + "\n".join(table))
    lines = lines.replace("{try}", "\n".join("- " + t for t in tries))
    with open(os.path.join(kit, "CHECKLIST.md"), "w", encoding="utf-8", newline="\n") as f:
        f.write(lines)
    print("wrote %s: %d designs" % (kit, sum(len(t) for t in rows.values())))


CHECKLIST = """# P23 sew-out kit: checklist

Made on {date} by `tools/make-sewout-kit-p23.py`. Machine: Husqvarna
Viking Topaz 20 (the `.vp3` files; DST files too), hoop 260 x 200 mm.
Sew each design on a medium woven fabric with a tear-away stabilizer, as
a normal job.

The exit test of P23: the text of a logo that is shapes with no font sews
as well as lettering of a font.

## The logo

{logo}

## The two ways side by side

On each sheet, the first line (navy) is lettering of the TrueType font,
and the second line (red) is lettering from the outlines of the same
letters.

{compare}

## Try it in the program

{try}

1. Open a new design and use **File > Import Artwork** with one of the
   SVG files in `try/`.
2. Select all the shapes (Ctrl+A).
3. Click **Lettering > Lettering from Shapes**.
4. Compare the letters with the second line of the sheet of that font.

## What to look at

1. **The same letters**: does each letter of the second line sew as the
   letter above it? Write the letters that look different.
2. **Dots and accents**: do the dots of "i" and the accents of
   "é" and "è" sew with their letters, with no long travel stitch?
3. **Small text**: does the small line of the logo ("est. 2026") sew as
   clean satin columns?
4. **Joints and ends**: is there a lump, a gap or a spike at a joint or
   at the end of a column?
5. **Trims and travel**: does a travel stitch show anywhere?
"""

if __name__ == "__main__":
    main()
