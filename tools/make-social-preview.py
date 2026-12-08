# Makes the social preview of the repository: data/icon/social-preview.png
# (1280 x 640 pixels). Sites show this picture when a person shares a link
# to the repository, and GitHub shows it on its topic pages. The owner
# uploads it on GitHub: Settings > General > Social preview (a PNG file
# smaller than 1 MB; the test packaging::the_social_preview_fits_github
# checks the size).
#
# The picture is one design, sewn by the program (`emb-cli mcp`) and drawn
# with the 3D thread look on a dark denim:
# - the logo (data/icon/icon.svg, read with tools/make-icon.py) as
#   embroidery: the hoop is a satin ring, the clamp, the needle and the
#   thread are satins and fills, and the star has ten facets in two colors,
#   each with its rows along its outer edge;
# - the name of the program, as lettering in a bundled embroidery font;
# - the constellation Lyra in running stitches with small stars. Its
#   brightest star, Vega, is the Weaver Star, Shokujo (ADR 0061).
# Only the tagline of the README and the list of features are printed text,
# in Lato (data/fonts, OFL). No picture comes from other software, and no
# picture is made by AI.
#
# Use:  cargo build --release -p emb-cli
#       python tools/make-social-preview.py [--out <file.png>]   (needs Pillow)

import argparse
import importlib.util
import json
import math
import os
import subprocess
import sys
import tempfile

from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WIDTH, HEIGHT = 1280, 640
TEXT = (236, 234, 242)
SOFT = (176, 172, 190)
# The threads.
LAVENDER = "#c9a8f0"  # the name, the light facets of the star, the thread
LINE = "#7d7596"  # the lines of the constellation
STARS = "#ece8f6"  # the stars of the constellation and the small stars
# The fabric: the weave of the fabric preset, in the color of the tile of
# the logo.
FABRIC = "denim"
# The lettering of the name.
NAME = "ShokujoDX"
NAME_FONT = "Poppins"
TAGLINE = "Free, open-source embroidery digitizing for Windows, macOS and Linux"
# The features, on lines that fit the text column.
DETAILS = ["Lettering", "Picture to design", "3D stitch view", "Touchscreen and Mobile* Support"]
DETAIL_STEP = 36  # from one line of the features to the next
# The layout, in pixels of the picture.
LOGO_HEIGHT = 440
LOGO_LEFT = 60
LOGO_GAP = 60  # from the logo to the text
MARGIN = 60  # at the right of the text
NAME_MAX_HEIGHT = 150
TEXT_DOWN = 10  # the text block is this much under the middle
LYRA_TOP, LYRA_RIGHT = 14, 50
SPARKLES = [(40, 70, 1.3), (500, 60, 1.0), (470, 560, 1.4), (30, 520, 0.9), (1225, 560, 1.1), (900, 590, 0.8)]  # x, y (px), radius (mm)
# The logo in the design: the hoop is 70 mm across.
HOOP_MM = 70.0
# Lyra: the J2000 position of each star (right ascension and declination,
# degrees) and the lines of the figure. The figure is turned 90 degrees so
# that it fits over the name.
LYRA = {
    "vega": (279.23, 38.78),
    "epsilon": (281.08, 39.67),
    "zeta": (281.19, 37.60),
    "delta": (283.63, 36.90),
    "gamma": (284.74, 32.69),
    "beta": (282.52, 33.36),
}
LYRA_LINES = [("vega", "epsilon"), ("epsilon", "zeta"), ("zeta", "vega"), ("zeta", "delta"), ("delta", "gamma"), ("gamma", "beta"), ("beta", "zeta")]
LYRA_MM_PER_DEGREE = 4.9
LYRA_TURN_DEG = -90.0
LYRA_GAP_MM = 1.7  # from a line to the middle of its star (more at Vega)


def tool(name):
    """Another tool of this folder, as a module."""
    path = os.path.join(ROOT, "tools", f"{name}.py")
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def emb_cli():
    """The release build of emb-cli."""
    name = "emb-cli.exe" if os.name == "nt" else "emb-cli"
    path = os.path.join(ROOT, "target", "release", name)
    if not os.path.isfile(path):
        sys.exit(f"{path} is not there: run `cargo build --release -p emb-cli` first")
    return path


class Session:
    """A session of `emb-cli mcp` (JSON-RPC, one message on each line)."""

    def __init__(self):
        self.p = subprocess.Popen(
            [emb_cli(), "mcp"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
        )
        self.next_id = 1
        self.request(
            "initialize",
            {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "make-social-preview", "version": "2"},
            },
        )

    def request(self, method, params):
        message = {"jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params}
        self.next_id += 1
        self.p.stdin.write((json.dumps(message) + "\n").encode("utf-8"))
        self.p.stdin.flush()
        line = self.p.stdout.readline()
        if not line:
            sys.exit("emb-cli mcp stopped")
        answer = json.loads(line)
        if "error" in answer:
            sys.exit(f"{method}: {answer['error']}")
        return answer["result"]

    def call(self, tool_name, **arguments):
        result = self.request("tools/call", {"name": tool_name, "arguments": arguments})
        text = "".join(c.get("text", "") for c in result.get("content", []))
        if result.get("isError"):
            sys.exit(f"{tool_name}: {text}")
        return text

    def json(self, tool_name, **arguments):
        return json.loads(self.call(tool_name, **arguments))

    def close(self):
        self.p.stdin.close()
        self.p.wait()


class Design:
    """Adds objects to the design of a session. The stitch settings of the
    new objects are set with one script at the end."""

    def __init__(self, s):
        self.s = s
        self.settings = []

    def add(self, path, stitch, color, width=None, **settings):
        args = dict(svg_path=path, stitch=stitch, color=color)
        if width is not None:
            args["width_mm"] = width
        oid = self.s.json("add_shape", **args)["added"]
        if settings:
            sets = "".join(f" s.{k} = {float(v):.3f};" for k, v in settings.items())
            self.settings.append(f"{{ let s = settings({oid});{sets} set_settings({oid}, s); }}")
        return oid

    def apply_settings(self):
        if self.settings:
            self.s.call("run_script", source="\n".join(self.settings))
            self.settings = []

    def box(self, ids):
        boxes = {o["id"]: o["box_mm"] for o in self.s.json("list_objects")["objects"]}
        x0 = min(boxes[i]["x"] for i in ids)
        y0 = min(boxes[i]["y"] for i in ids)
        x1 = max(boxes[i]["x"] + boxes[i]["width"] for i in ids)
        y1 = max(boxes[i]["y"] + boxes[i]["height"] for i in ids)
        return x0, y0, x1, y1

    def move(self, ids, left=None, top=None, cy=None):
        """Moves objects so that their box has its left side, top side or
        middle at the given place (mm)."""
        x0, y0, x1, y1 = self.box(ids)
        dx = left - x0 if left is not None else 0.0
        dy = top - y0 if top is not None else (cy - (y0 + y1) / 2 if cy is not None else 0.0)
        self.s.call("move_objects", ids=ids, dx=dx, dy=dy)


def svg(points, close=True):
    d = "M " + " L ".join(f"{x:.3f} {y:.3f}" for x, y in points)
    return d + (" Z" if close else "")


def inside(pt, poly):
    """True if the point is inside the polygon (even-odd rule)."""
    x, y = pt
    c = False
    for i in range(len(poly)):
        x1, y1 = poly[i]
        x2, y2 = poly[(i + 1) % len(poly)]
        if (y1 > y) != (y2 > y) and x < (x2 - x1) * (y - y1) / (y2 - y1) + x1:
            c = not c
    return c


def bounds(poly):
    xs = [p[0] for p in poly]
    ys = [p[1] for p in poly]
    return min(xs), min(ys), max(xs), max(ys)


def star_points(cx, cy, r_out, r_in, n):
    """A star with n points, one point up."""
    pts = []
    for i in range(2 * n):
        r = r_out if i % 2 == 0 else r_in
        a = math.radians(-90 + 180 * i / n)
        pts.append((cx + r * math.cos(a), cy + r * math.sin(a)))
    return pts


def sew_logo(d, shape, logo_color):
    """The logo as embroidery, from the polygons of the mask of the logo
    (tools/make-icon.py `read_logo`). The polygons are, in
    their order: the hoop; the space round the clamp, the clamp, the screw,
    the knob; the space round the thread, the thread, its knot; the space
    round the needle, the needle, its eye; the space round the star, the
    star. Returns the ids of the objects."""
    P = [poly for poly, _ in shape]
    if len(P) != 13:
        sys.exit(f"the logo has {len(P)} polygons, not 13: change sew_logo for the new logo")
    hoop, _, clamp, screw, knob, thread_space, thread, knot, needle_space, needle, eye, _, star = P
    x0, y0, x1, y1 = bounds(hoop)
    cx, cy, r_out = (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2
    r_in = min(math.hypot(x - cx, y - cy) for x, y in hoop)
    k = HOOP_MM / (2 * r_out)  # mm for each unit of the logo

    def mm(points):
        return [((x - cx) * k, (y - cy) * k) for x, y in points]

    ids = []
    # The hoop: satin arcs on the middle circle, cut where the thread and
    # the needle go across it.
    r_mid, steps = (r_in + r_out) / 2, 720
    on_circle = [(cx + r_mid * math.cos(2 * math.pi * i / steps), cy + r_mid * math.sin(2 * math.pi * i / steps)) for i in range(steps)]
    cut = [inside(p, thread_space) or inside(p, needle_space) for p in on_circle]
    start = cut.index(True)
    arcs, arc = [], []
    for j in range(steps + 1):
        i = (start + j) % steps
        if not cut[i]:
            arc.append(on_circle[i])
        elif arc:
            arcs.append(arc)
            arc = []
    for arc in arcs:
        ids.append(d.add(svg(mm(arc), close=False), "satin", logo_color, width=(r_out - r_in) * k))

    # The clamp: the block, the screw and the knob, as satins.
    bx0, by0, bx1, by1 = bounds(clamp)
    ids.append(d.add(svg(mm([(bx0 + 5, (by0 + by1) / 2), (bx1 - 5, (by0 + by1) / 2)]), close=False), "satin", logo_color, width=(by1 - by0) * k, split_mm=12))
    sx0, sy0, sx1, sy1 = bounds(screw)
    ids.append(d.add(svg(mm([((sx0 + sx1) / 2, sy1 - 4), ((sx0 + sx1) / 2, sy0 + 10)]), close=False), "satin", logo_color, width=(sx1 - sx0) * k))
    kx0, ky0, kx1, ky1 = bounds(knob)
    h = ky1 - ky0
    ids.append(d.add(svg(mm([(kx0 + h / 4, (ky0 + ky1) / 2), (kx1 - h / 4, (ky0 + ky1) / 2)]), close=False), "satin", logo_color, width=h * k))

    # The needle: rows across it (square to the long side of the eye), and
    # the eye a hole.
    (ex0, ey0), (ex1, ey1) = eye[0], eye[1]
    across = math.degrees(math.atan2(ey1 - ey0, ex1 - ex0)) + 90
    ids.append(d.add(svg(mm(needle)) + " " + svg(mm(eye)), "fill", logo_color, angle_deg=across, stitch_length_mm=7))

    # The thread: a narrow satin on the middle line of its band, and its
    # knot, a little larger than in the logo so that it shows.
    half = len(thread) // 2
    middle = [((p[0] + q[0]) / 2, (p[1] + q[1]) / 2) for p, q in zip(thread[:half], reversed(thread[half:]))]
    width = sum(math.hypot(p[0] - q[0], p[1] - q[1]) for p, q in zip(thread[:half], reversed(thread[half:]))) / half
    ids.append(d.add(svg(mm(middle[::3] + [middle[-1]]), close=False), "satin", LAVENDER, width=width * k))
    nx0, ny0, nx1, ny1 = bounds(knot)
    (kx, ky), r = mm([((nx0 + nx1) / 2, (ny0 + ny1) / 2)])[0], (nx1 - nx0) / 2 * 1.4 * k
    ids.append(d.add(svg(star_points(kx, ky, r, r, 12)), "fill", LAVENDER))

    # The star: ten facets in two colors, each with its rows along its
    # outer edge, so that the light makes it look cut.
    tips = star[0::2]
    c = (sum(p[0] for p in tips) / len(tips), sum(p[1] for p in tips) / len(tips))
    for i in range(0, len(star), 2):
        tip = star[i]
        for valley, color in ((star[i - 1], LAVENDER), (star[(i + 1) % len(star)], logo_color)):
            angle = math.degrees(math.atan2(tip[1] - valley[1], tip[0] - valley[0]))
            ids.append(d.add(svg(mm([c, valley, tip])), "fill", color, angle_deg=angle))
    d.apply_settings()
    return ids


def sew_lyra(d):
    """The constellation Lyra with Vega at 0, 0. Returns the ids."""
    ra0, dec0 = LYRA["vega"]
    scale = math.cos(math.radians(36)) * LYRA_MM_PER_DEGREE
    turn = math.radians(LYRA_TURN_DEG)
    at = {}
    for star, (ra, dec) in LYRA.items():
        # East is at the left on a map of the sky.
        x, y = -(ra - ra0) * scale, -(dec - dec0) * LYRA_MM_PER_DEGREE
        at[star] = (x * math.cos(turn) - y * math.sin(turn), x * math.sin(turn) + y * math.cos(turn))
    ids = []
    for p, q in LYRA_LINES:
        (x1, y1), (x2, y2) = at[p], at[q]
        length = math.hypot(x2 - x1, y2 - y1)
        ux, uy = (x2 - x1) / length, (y2 - y1) / length
        g1 = LYRA_GAP_MM + (0.8 if p == "vega" else 0)
        g2 = LYRA_GAP_MM + (0.8 if q == "vega" else 0)
        ids.append(d.add(svg([(x1 + ux * g1, y1 + uy * g1), (x2 - ux * g2, y2 - uy * g2)], close=False), "run", LINE))
    for star, (x, y) in at.items():
        if star == "vega":
            pts = star_points(x, y, 2.6, 1.05, 5)
        else:
            pts = star_points(x, y, 1.4, 0.55, 4)
        ids.append(d.add(svg(pts), "fill", STARS, angle_deg=90))
    d.apply_settings()
    return ids


def font(name, size):
    return ImageFont.truetype(os.path.join(ROOT, "data", "fonts", name), size)


def wrap(draw, words, fnt, width, sep=" "):
    """The lines of a list of words (with sep between them) that fit in a width."""
    lines, line = [], ""
    for word in words:
        trial = f"{line}{sep}{word}" if line else word
        if draw.textlength(trial, font=fnt) <= width or not line:
            line = trial
        else:
            lines.append(line)
            line = word
    if line:
        lines.append(line)
    return lines


def make(folder):
    """The picture: the sewn design, then the printed text on it."""
    probe = ImageDraw.Draw(Image.new("RGB", (1, 1)))
    tag_font = font("Lato-Bold.ttf", 34)
    detail_font = font("Lato-Regular.ttf", 26)
    _, _, tile, ink, shape = tool("make-icon").read_logo(os.path.join(ROOT, "data", "icon", "icon.svg"))
    logo_color = "#%02x%02x%02x" % ink

    s = Session()
    s.call("new_design", name="Social preview", discard_changes=True)
    d = Design(s)

    # The logo sets the scale: px is the pixels of the picture for each mm.
    logo = sew_logo(d, shape, logo_color)
    lx0, ly0, lx1, ly1 = d.box(logo)
    px = LOGO_HEIGHT / (ly1 - ly0)
    d.move(logo, left=LOGO_LEFT / px, cy=HEIGHT / 2 / px)

    # The name: as wide as the text column, at most NAME_MAX_HEIGHT high.
    text_x = LOGO_LEFT + (lx1 - lx0) * px + LOGO_GAP
    room = WIDTH - MARGIN - text_x
    name = [s.json("add_lettering", text=NAME, font=NAME_FONT, height_mm=20, color=LAVENDER)["added"]]
    nx0, ny0, nx1, ny1 = d.box(name)
    factor = min(room / px / (nx1 - nx0), NAME_MAX_HEIGHT / px / (ny1 - ny0))
    s.call("scale_objects", ids=name, factor=factor)
    name_height = (ny1 - ny0) * factor * px
    tag_lines = wrap(probe, TAGLINE.split(), tag_font, room)
    detail_lines = wrap(probe, DETAILS, detail_font, room, sep="  ·  ")
    block = name_height + 40 + 46 * len(tag_lines) + 24 + 34 + DETAIL_STEP * (len(detail_lines) - 1)
    text_top = (HEIGHT - block) / 2 + TEXT_DOWN
    d.move(name, left=text_x / px, top=text_top / px)

    # Lyra in the top right corner.
    lyra = sew_lyra(d)
    cx0, _, cx1, _ = d.box(lyra)
    d.move(lyra, left=(WIDTH - LYRA_RIGHT) / px - (cx1 - cx0), top=LYRA_TOP / px)

    # Small stars.
    for x, y, r in SPARKLES:
        d.add(svg(star_points(x / px, y / px, r, r * 0.36, 4)), "fill", STARS, angle_deg=90)
    d.apply_settings()

    # Two short runs outside the corners, so that the picture of the design
    # covers all of the preview (the picture is cut to the preview after).
    for x, y in ((-6.0, -6.0), (WIDTH / px + 6, HEIGHT / px + 6)):
        d.add(f"M {x:.2f} {y:.2f} L {x + 1.5:.2f} {y:.2f}", "run", logo_color)

    # The fabric: the weave of the preset in the color of the tile. The
    # project file gets them, so that the settings of the objects stay as
    # they are (a new fabric changes them).
    project = os.path.join(folder, "preview.embproj")
    s.call("save_design", path=project)
    data = json.load(open(project, encoding="utf-8"))
    data["design"]["fabric"] = FABRIC
    data["design"]["background"] = "#%02x%02x%02x" % tile
    with open(project, "w", encoding="utf-8") as f:
        json.dump(data, f)
    s.call("open_design", path=project, discard_changes=True)
    box = s.json("design_info")["box_mm"]
    # The picture has 2 mm round the box and at most 2,000 pixels on a side.
    # (The answer gives the pixels for each mm rounded: use the exact value.)
    picture_px = min(20.0, 1999.0 / (max(box["width"], box["height"]) + 4))
    path = os.path.join(folder, "sewn.png")
    s.call("picture", path=path, px_per_mm=picture_px)
    s.close()
    sewn = Image.open(path).convert("RGB")
    left = (2 - box["x"]) * picture_px
    top = (2 - box["y"]) * picture_px
    crop = (round(left), round(top), round(left + WIDTH / px * picture_px), round(top + HEIGHT / px * picture_px))
    out = sewn.crop(crop).resize((WIDTH, HEIGHT), Image.LANCZOS)

    draw = ImageDraw.Draw(out)
    y = text_top + name_height + 40
    for line in tag_lines:
        draw.text((text_x, y), line, font=tag_font, fill=TEXT)
        y += 46
    y += 24
    for line in detail_lines:
        draw.text((text_x, y), line, font=detail_font, fill=SOFT)
        y += DETAIL_STEP
    return out


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default=os.path.join(ROOT, "data", "icon", "social-preview.png"))
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as folder:
        picture = make(folder)
    picture.save(args.out, optimize=True)
    size = os.path.getsize(args.out)
    print(f"Wrote {args.out} ({picture.width} x {picture.height}, {size / 1024:.0f} KB)")
    if size >= 1024 * 1024:
        sys.exit("The picture is 1 MB or larger: GitHub does not take it")


if __name__ == "__main__":
    main()
