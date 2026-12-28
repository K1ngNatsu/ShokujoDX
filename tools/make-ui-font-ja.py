# Makes data/fonts/ui/noto-sans-jp-1.ttf: the Japanese characters of the
# windows of the web version (ADR 0394). A page cannot use the fonts of the
# computer; the desktop program does, and has no need for this file.
#
# Source: Noto Sans JP of Google Fonts (SIL Open Font License 1.1),
#   https://github.com/google/fonts/tree/main/ofl/notosansjp
# The weight 400 of the variable font, with the characters of JIS X 0208
# and those of our Japanese texts.
#
# Use:  pip install fonttools
#       python tools/make-ui-font-ja.py "<folder>/NotoSansJP[wght].ttf"
# After a change of the file, give it the next number, here, in
# crates/emb-app/src/web/parts.rs and in tools/build-web.py: a browser keeps
# a part by its name.

import glob
import os
import sys

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "data", "fonts", "ui", "noto-sans-jp-1.ttf")

chars = set(map(chr, range(0x20, 0x7F)))
for a in [*range(0x81, 0xA0), *range(0xE0, 0xF0)]:
    for b in range(0x40, 0xFD):
        try:
            chars.add(bytes([a, b]).decode("shift_jis"))
        except UnicodeDecodeError:
            pass
for f in [os.path.join(ROOT, "data", "lang", "ja.toml"), *glob.glob(os.path.join(ROOT, "docs", "help", "ja", "*.md"))]:
    with open(f, encoding="utf-8") as t:
        chars.update(t.read())

font = TTFont(sys.argv[1])
font = instancer.instantiateVariableFont(font, {"wght": 400})
options = subset.Options()
options.layout_features = []
options.hinting = False
options.name_IDs = [0, 1, 2, 3, 4, 5, 6, 13, 14]
s = subset.Subsetter(options)
s.populate(unicodes=[ord(c) for c in chars if c.isprintable()])
s.subset(font)
font.save(OUT)
print(OUT, len(font.getBestCmap()), "characters", os.path.getsize(OUT), "bytes")
