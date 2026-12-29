# Joins the font packages of data/font-packages in one zip file with all their
# fonts: shokujodx-fonts-all.zip. The program imports it as one package
# (File > My Assets > Import a package).
#
#   python tools/join-font-packages.py <folder>
#
# The release workflow makes the file for each release. It is not in the
# repository: its fonts are there already.

import glob
import os
import re
import sys
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
NAME = "shokujodx-fonts-all.zip"


def main():
    if len(sys.argv) != 2:
        sys.exit("usage: python tools/join-font-packages.py <folder>")
    fonts, lines, count = {}, [], 0
    for path in sorted(glob.glob(os.path.join(ROOT, "data", "font-packages", "shokujodx-fonts-*.zip"))):
        with zipfile.ZipFile(path) as z:
            readme = z.read("README.txt").decode("utf-8")
            title = re.match(r"ShokujoDX font package: (.+)", readme)[1]
            lines += ["", title + ":"] + re.findall(r"^  .+$", readme, re.M)
            for name in z.namelist():
                if name == "README.txt":
                    continue
                if name in fonts:
                    sys.exit("%s is in two packages" % name)
                fonts[name] = z.read(name)
                count += name.endswith(".embfont")
    # The first line is the mark of a font package of the program
    # (crates/emb-app/src/incoming.rs).
    head = [
        "ShokujoDX font package: All extra fonts",
        "",
        "The %d fonts of all the font packages in one file." % count,
        "",
        "To add the fonts: File > My Assets > Import a package, and choose this zip file.",
        "",
        "Each font is a Modified Version of a font under the SIL Open Font License,",
        "Version 1.1: the letters are embroidery objects. A font whose license has a",
        "Reserved Font Name has a new name. The license text of each font is next to it",
        "(<name>-OFL.txt); the notes in each font file name its source.",
        "",
        "Font (file): source font",
    ]
    os.makedirs(sys.argv[1], exist_ok=True)
    out = os.path.join(sys.argv[1], NAME)
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for name, data in [("README.txt", "\n".join(head + lines).encode("utf-8") + b"\n")] + sorted(fonts.items()):
            info = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            z.writestr(info, data, compresslevel=9)
    with zipfile.ZipFile(out) as z:
        if z.testzip() or sum(n.endswith(".embfont") for n in z.namelist()) != count:
            sys.exit("%s is damaged" % out)
    print("wrote %s: %d fonts, %.1f MB" % (out, count, os.path.getsize(out) / 1e6))


if __name__ == "__main__":
    main()
