<div align="center">

<img src="data/icon/icon-256.png" alt="ShokujoDX icon: a purple star in an embroidery hoop with a needle and a thread" width="160">

# ShokujoDX

**Free, open-source embroidery digitizing for Windows, macOS and Linux.**

Draw a shape, type a name or start from a picture.<br>
ShokujoDX makes the stitches and writes the file for your machine.

[![Latest release](https://img.shields.io/github/v/release/K1ngNatsu/ShokujoDX?label=download&color=2b6cb0)](https://github.com/K1ngNatsu/ShokujoDX/releases/latest)
[![CI](https://github.com/K1ngNatsu/ShokujoDX/actions/workflows/ci.yml/badge.svg)](https://github.com/K1ngNatsu/ShokujoDX/actions/workflows/ci.yml)
[![License: GPL v3](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE)
![Windows | macOS | Linux](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey)

[**Download**](https://github.com/K1ngNatsu/ShokujoDX/releases/latest) ·
[**Try it in your browser**](https://k1ngnatsu.github.io/ShokujoDX/) ·
[Features](#features) ·
[Get started](#get-started) ·
[What's new](docs/help/whats-new.md) ·
[Help](docs/help/) ·
[Questions](https://github.com/K1ngNatsu/ShokujoDX/discussions)

<br>

<img src="docs/readme/program.png" alt="The ShokujoDX window: the top of a round club patch in the 3D stitch view, with satin lettering on an arc, a tree and a gold ring, and the Object Properties of the selected lettering and the Sequence panel" width="100%">

<sub>A club patch in the 3D stitch view. The program made this picture and the pictures under "A closer look" itself.</sub>

</div>

---

## Why ShokujoDX

- **For home embroiderers and small shops,** with a single-needle home
  machine or a multi-needle machine.
- **Professional tools, no price tag.** The full workflow of a commercial
  digitizer: all the stitch types, lettering, Picture to design,
  multi-hoop layouts, production sheets and shop tools.
- **Easy to learn.** A ribbon of commands by task, a simple mode with large
  buttons, help on every button (push **F1**) and 31 step-by-step
  tutorials, in English, German, Spanish and Japanese.
- **Tested on real fabric.** The test designs of the first 14 roadmap
  phases sew correctly on a Husqvarna Viking Topaz 20.
- **Your files stay yours.** No account and no subscription. The program
  uses the network only to ask GitHub for a new version, and only if you
  permit it (see [privacy](#code-signing-policy)). The project file keeps
  every object editable, and the program writes the formats of all the
  large machine brands.

## A closer look

<table>
<tr>
<td width="33%" valign="top"><img src="docs/readme/picture-to-design.png" alt="The Picture to Design window at its Finish step: a flat logo of a mountain, a sun and a hill in a gold ring, sewn on khaki fabric" width="100%"><br><b>Picture to Design.</b> A logo or a photo becomes stitches in six steps. The checks find threads that do not show on the fabric.</td>
<td width="33%" valign="top"><img src="docs/readme/close-up.png" alt="A close view of the 3D stitch view: white satin letters and a gold satin ring on a navy fill" width="100%"><br><b>The 3D stitch view.</b> Each thread with its height, its sheen and its shadow, on the weave of the fabric.</td>
<td width="33%" valign="top"><img src="docs/readme/lettering.png" alt="Sewn lettering: a word in a script font, a word in a varsity font, and words in Arabic and Devanagari" width="100%"><br><b>Lettering.</b> 108 embroidery fonts and the fonts of your computer, also joined scripts, Arabic and Devanagari.</td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/readme/product.png" alt="The club patch on the left chest of a gray T-shirt" width="100%"><br><b>On the product.</b> See the design on a shirt, a cap, a bag or a photo of your own product before you sew.</td>
<td width="33%" valign="top"><img src="docs/readme/sketch.png" alt="Sketch mode: a badge sketch with its dimensions and constraints" width="100%"><br><b>Parametric sketch.</b> Draw with exact sizes, constraints and dimensions, as in a CAD program.</td>
<td width="33%" valign="top"><img src="docs/readme/sew-out.gif" alt="An animation of the club patch as it sews, from the underlay to the gold ring" width="100%"><br><b>The sew-out.</b> See the design sew, stitch by stitch, before the machine does.</td>
</tr>
</table>

## Features

**[Digitize](docs/help/digitizing.md)**
- Running, satin and fill stitches, drawn point by point, by hand, or as
  rectangles, ellipses, stars and rings.
- Satin columns, turning fills, stitch angles, appliqué with cutter files,
  and a full set of reshape and sew-order tools.

**[Stitch types and effects](docs/help/stitch-types.md)**
- More than 25 fill types (contour, spiral, radial, motif, stipple,
  meander, tartan, gradient, lace mesh and more) and many column types.
- Effects such as raised satin, trapunto, cording, color blends,
  buttonholes and decorative borders.

**[Lettering](docs/help/lettering.md)**
- 108 embroidery fonts, each with a quality score, and more in font
  packages; plus the TrueType and OpenType fonts of your computer.
- Text shaping: ligatures, the joined letters of script fonts, Arabic and
  Devanagari.
- Japanese lettering: kana and kanji as satin columns that follow the
  strokes, with few trims; two Japanese embroidery fonts (the 2,136 jōyō
  kanji) in a font package.
- Bold, italic, underline and stacked text; text on arcs, circles and
  lines; monograms, team names and a lettering kiosk for shops.
- Lettering from shapes: the text of a logo that is outlines with no font
  sews as lettering, with satin columns and few trims (also Japanese
  text).

**[Pictures and artwork](docs/help/pictures.md)**
- **Picture to design:** a wizard that removes the background, finds the
  colors and makes the stitches (small text in a logo sews as lettering);
  also photo stitch and cross stitch.
- Trace pictures, and import SVG, PDF, AI, EPS, EMF and WMF artwork.
- **Designs of other programs:** Recognize Objects makes the stitches of a
  machine file into runs, satin columns and fills again (also with the
  outlines of the design); read and write Ink/Stitch files, and convert its
  fonts.

**[Parametric sketch](docs/help/sketch.md)**
- Draw with exact sizes, as in a CAD program: constraints, dimensions and
  parameters (`width = 60 mm`).
- The regions of a sketch become fills and satins that change with it.
- Patterns whose copies follow, a key for each command, and borders that
  follow the sketch.

**[See it before you sew](docs/help/3d-view.md)**
- A 3D stitch view: the thread with its height, its sheen and its shadows
  on the weave of the fabric; a view from an angle, a magnifier, and
  checks for fabric that shows through and for thread that is too high.
- The design on a product (shirts, caps, bags and towels, or a photo of
  your own product): front and back, two colors, a turntable, and a page
  on the approval sheet.

**[Production and shop](docs/help/files-and-output.md)**
- A machine library of 123 profiles, your own machines, and the standard
  hoops; designs larger than the hoop in hoopings with registration marks.
- Thread charts of 75 brands, a stitch player, a density map and design
  checks.
- Output in one step: the machine file, worksheets and approval sheets
  (PDF), a 3D thread picture, and Send to USB.
- Quotes and run times, order details with a barcode, thread stock and
  scripts.
- **Your own AI agent can use the program:** `emb-cli mcp` gives it tools
  (MCP) to make, check, export and show designs. The program has no AI in
  it and no network code (help topic "Agents").

**[Specialty](docs/help/specialty.md)**
- Free-standing lace, quilting, puff (3D foam), cross stitch, rhinestones,
  cutwork and towel designs.

## Machines and formats

ShokujoDX knows the embroidery area, the hoops and the file format of
home machines of **Brother, Baby Lock, Janome, Elna, Husqvarna Viking,
Pfaff, Singer, Bernina and bernette**, and of the multi-needle machines of
**Tajima, Happy, Toyota, Ricoma, BAI, Highland and Barudan**. A generic
profile for each file format covers the other machines, and you can add
your own machine and share it.

| | Formats |
| --- | --- |
| **Write** | DST, VP3, PES, PEC, EXP, JEF, XXX, TBF, TAP, U01 |
| **Read** | All of the above, plus SEW, HUS, SHV, DSB, DSZ, 10O, 100, DAT and 22 more |
| **Project** | `.embproj` (every object and setting, to change later) |
| **Artwork** | SVG, PDF, AI, EPS, EMF and WMF in; SVG, EMF, DXF, PDF, PNG and CSV out |
| **Ink/Stitch** | SVG files with Ink/Stitch settings in and out; its fonts in |

The full list is in [the file formats help](docs/help/file-formats.md).

## Get started

### Try it in your browser

No install: open [ShokujoDX in your browser](https://k1ngnatsu.github.io/ShokujoDX/) on a
computer, a tablet or a phone. It is a trial of the browser version:
**File > Open** uploads a design and **Save** and **Export** download a
file, your designs stay on your device, and some commands need the
desktop program. The first visit downloads about 55 MB, then the browser
keeps it. On a phone or a tablet, **Add to Home Screen** makes it an app
that also works offline.

### Install

Get the file for your system from the
[latest release](https://github.com/K1ngNatsu/ShokujoDX/releases/latest).

| System | File | Install |
| --- | --- | --- |
| Windows 10 or 11 (64-bit) | `ShokujoDX-…-windows-setup.exe` | Start it and follow the steps. No administrator rights needed. |
| Windows, no install | `ShokujoDX-…-windows-portable.zip` | Unzip the folder anywhere and start `ShokujoDX.exe`. |
| macOS 10.15 or later | `ShokujoDX-…-macos.dmg` | Open it and drag **ShokujoDX** to **Applications**. |
| Debian, Ubuntu, Linux Mint | `ShokujoDX-…-linux-amd64.deb` | `sudo apt install ./ShokujoDX-…-linux-amd64.deb` |
| Other Linux (64-bit) | `ShokujoDX-…-linux-x86_64.AppImage` | `chmod +x` the file, then start it. |

The packages have no code signature yet, so the system can warn you the
first time. On Windows, click **More info**, then **Run anyway**. On
macOS, open **System Settings > Privacy & Security** and click **Open
Anyway**. The project plans to apply again to the SignPath Foundation for
free code signing of the Windows files: see the
[code signing policy](#code-signing-policy).

### Your first design

1. **Pick your machine.** The first start asks for your machine and your
   hoop, so the program writes the file that your machine reads.
2. **Make the design.** Draw on the **Digitize** tab, type on the
   **Lettering** tab, or start from a picture with **Artwork > Picture to
   Design**.
3. **Sew it.** Click **Design > Output Design** for the machine file and a
   worksheet, or **Send to USB**.
4. **Keep it.** Save the project (**Ctrl+S**) to change the design later.

Push **F1** on any button for help. Test each new design on scrap fabric
first.

<details>
<summary><b>Upgrade, uninstall and problems at the start</b></summary>

- **Upgrade:** install the new version over the old one. The Windows
  installer removes the older version first; your settings and designs
  stay.
- **New versions:** the installer (or the first start) asks if the
  program looks for a new version when it starts. **Help > Check for
  Updates** looks at once, and **Options** changes the choice. The
  program shows the new version and its download page; you install it
  yourself.
- **Uninstall:** Windows: **Settings > Apps** (or delete the folder of the
  zip). macOS: drag the app to the Trash. Linux: `sudo apt remove
  shokujodx`, or delete the AppImage. The settings stay in
  `%APPDATA%\ShokujoDX` (Windows), `~/Library/Application
  Support/ShokujoDX` (macOS) or `~/.config/shokujodx` (Linux).
- **The program does not start:** it tries the graphics card, then
  OpenGL, then the software renderer, and shows a message if none works.
  Start it with `--diagnose` to write a report (`diagnose.txt` in the
  settings folder) and send it with your feedback. The help topic
  [Questions and problems](docs/help/troubleshooting.md) has more.
- **Checksums:** `SHA256SUMS.txt` on the release page.

</details>

<details>
<summary><b>Questions people ask</b></summary>

- **Is it really free?** Yes. It is open source under the GPL, with no
  account, no subscription, no advertisements and no paid version.
- **Can it open the files of my other embroidery program?** It reads the
  machine files that all programs write (DST, PES, JEF, VP3 and more),
  and **Recognize Objects** makes their stitches into objects that you
  can edit again. It cannot open the project files of closed-source
  programs: their formats are not public.
- **Does it work with my machine?** Yes, if your machine reads one of the
  formats in the table above. The first start asks for your machine and
  your hoop. If your machine is not in the list, use the generic profile
  of its format, or add the machine.
- **What computer do I need?** A 64-bit computer with Windows 10 or 11,
  macOS 10.15 or later, or Linux. A graphics card makes the 3D view
  faster; with no graphics card, the program uses a software renderer.
- **Who makes it?** One owner, who sets the scope, makes the decisions
  and sews the tests on a real machine, with Claude, which writes most of
  the code (see [Contributors](#contributors)).

</details>

## Project status

- **Sewn and checked:** the test designs of the first 14 phases of the
  roadmap sew correctly on a Husqvarna Viking Topaz 20: the stitch types,
  lettering, Picture to Design, hooping and output, the shop tools and
  sketch mode.
- **Done in the program, tests on fabric open:** the later work, all of
  it in version 0.8.3: the product view, the 3D stitch view, Japanese
  lettering and letter shapes, designs of other programs, test swatches,
  lettering from shapes, Picture to Design for logos, and touch screens.
- **Not tested yet:** cap frames, cutwork machines and other machines
  that the owner does not have, and tests with new users.

Sew-out results from **your** machine help a lot: see
[Questions and feedback](#questions-and-feedback). The phases are in the
[roadmap](docs/design/roadmap.md), and all the open work is in one list:
[open work](docs/design/open-work.md).

## Questions and feedback

- **A question, an idea or a design to show:**
  [Discussions](https://github.com/K1ngNatsu/ShokujoDX/discussions).
- **A bug:** [report it](https://github.com/K1ngNatsu/ShokujoDX/issues/new?template=1-bug-report.yml),
  with the build information (**File > About**, then **Copy build
  information**).
- **A sew-out:** [share the result](https://github.com/K1ngNatsu/ShokujoDX/issues/new?template=2-sew-out-result.yml),
  good or bad.
- **A machine that is not in the list:**
  [send its data](https://github.com/K1ngNatsu/ShokujoDX/issues/new?template=3-machine-data.yml).
- **A feature:** [ask for it](https://github.com/K1ngNatsu/ShokujoDX/issues/new?template=4-feature-request.yml).

If ShokujoDX helps you, give the repository a star and tell other
embroiderers about it. That helps more people find the program.

## For developers

<details>
<summary><b>Build from source</b></summary>

You need [Git](https://git-scm.com) and [Rust](https://rustup.rs) 1.95 or
later. On Linux, also install the libraries of the window system:

```bash
sudo apt-get install libxcb-render0-dev libxcb-shape0-dev \
  libxcb-xfixes0-dev libxkbcommon-dev libssl-dev
```

Then:

```bash
git clone https://github.com/K1ngNatsu/ShokujoDX.git
cd ShokujoDX
cargo run -p emb-app --release
```

The first build takes some minutes. The program reads `data/` (hoops,
machines, fabrics, thread charts, fonts and translations), so you can
change the presets without a new build.

Packages go to `dist/`:

```powershell
powershell -ExecutionPolicy Bypass -File tools\package-windows.ps1 -Installer
```

```bash
tools/package-macos.sh
tools/package-linux.sh
```

The Windows installer needs [Inno Setup 6](https://jrsoftware.org/isinfo.php).

</details>

<details>
<summary><b>Command-line tool</b></summary>

`emb-cli` does the work of the program with no window, for scripts and
batch work. Build it with `cargo build --release -p emb-cli`.

| Command | What it does |
| --- | --- |
| `convert <in> <out>` | Stitch a design or read a machine file, and write a machine file, JSON or SVG |
| `stitch <in>` | Print the stitch summary, thread use and density warnings |
| `output <in>... --dir <dir>` | Batch output: machine files, worksheets, pictures |
| `library <folder>...` | Search design folders; write a design list or a catalog |
| `cutter`, `bling`, `chart` | Appliqué cutter files, rhinestone templates, cross-stitch charts |
| `font <font.ttf> <out.embfont>` | Make an embroidery font from a TrueType font |
| `quote <in>` | The price and the run time of an order |
| `swatch <in> <out> --setting <name>` | Test swatches: copies of objects with a setting in steps, each with its value |
| `check <file>`, `fix <file> <out>` | Check the stitches of a machine file, and fix what can be fixed |
| `mcp` | The MCP server for your own AI agent (help topic "Agents") |
| `script <script.rhai> <in>...` | Run a script on designs |

`emb-cli --help` lists all commands and options.

</details>

<details>
<summary><b>Project layout</b></summary>

| Crate | Purpose |
| --- | --- |
| `emb-geom` | 2D geometry: paths, polygons, booleans, offsets |
| `emb-model` | The design model, undo and redo, hoops, machines, the project format |
| `emb-stitch` | Stitch generation: all stitch types, underlay, routing, sew order |
| `emb-formats` | Machine file formats, artwork import, Ink/Stitch files |
| `emb-render` | Stitch pictures, the 3D stitch view, products, sheets and PDF output |
| `emb-letter` | Fonts, letters and text layout |
| `emb-art` | Pictures: tracing, background removal, Picture to design; the objects of a stitch file |
| `emb-library` | The design library and thumbnails |
| `emb-script` | Scripts in Rhai |
| `emb-sketch` | Parametric sketches: constraints, the solver, sketch edits |
| `emb-cli` | The command-line tool and the test corpus |
| `emb-app` | The desktop program (egui) |
| `emb-thumbnail` | The Windows thumbnail handler for Explorer |

The engine crates have no UI and no C or C++ dependency. The
[specification](docs/SPEC.md) has the rules of the project, and
[docs/adr](docs/adr/) has one short record for each decision.

</details>

## Contributing

Bug reports, sew-out photos, translations and code are welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) first. The most important rule: do not
decompile, disassemble or copy code, assets or sample files of
closed-source embroidery software.

## About the name

Shokujo (織女, "the weaving woman") is the Weaver Star (Vega) of the
Tanabata legend, who weaves the finest cloth of the sky. On Tanabata
people asked her for skill in weaving and needlework. DX is for deluxe.

## Contributors

- **[@K1ngNatsu](https://github.com/K1ngNatsu)**: the owner. The
  idea, the scope and the decisions, and the sew-out tests on a real
  machine.
- **Evan Rush** ([@rushyrush](https://github.com/rushyrush)): the review of
  the names and trademarks of other products, the trademark notes, and the
  list of the bundled fonts and thread charts.
- **Claude** (Anthropic, through [Claude Code](https://claude.com/claude-code)):
  most of the code, the tests and the documentation, made at the request
  and under the direction of the owner.

## Code signing policy

**Now, the Windows files of the releases have no signature.** The
project applied to the SignPath Foundation for free code signing. The
Foundation did not accept the first application (2026-12-07): it
accepts projects that have more users. The project will apply again.

When the Foundation accepts the project: free code signing provided by
[SignPath.io](https://about.signpath.io), certificate by
[SignPath Foundation](https://signpath.org). From the first release
after that, the Windows files are signed: the program, the command-line tool `emb-cli`, the thumbnail handler and the
installer. Until then, they have no signature. GitHub Actions builds
each signed file from the source code in this repository
(`.github/workflows/release.yml`), and each release is signed only after
a manual approval. The macOS and Linux packages are not signed through
SignPath.

Team roles:

- Committers and reviewers: [K1ngNatsu](https://github.com/K1ngNatsu),
  the owner. A change from another person (a pull request) gets a review
  before it is merged. The code that Claude writes (see
  [Contributors](#contributors)) comes into the repository through the
  owner, under the direction of the owner.
- Approvers: [K1ngNatsu](https://github.com/K1ngNatsu).

Privacy: This program will not transfer any information to other
networked systems unless specifically requested by the user or the
person installing or operating it. Its only use of the network is the
update check: it asks GitHub for the newest release, only when the user
turns the check on (the installer and the first start ask) or clicks
**Help > Check for Updates**. It sends no data about the user or the
designs. The
[GitHub privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement)
applies to that request. The program has no other network code.

## Trademarks

ShokujoDX is not affiliated with, endorsed by, or connected to any commercial
embroidery software company or machine maker. Other product and company names in this
repository are trademarks or registered trademarks of their respective
owners. They are named only to describe facts (a file format, a machine, a
thread brand, or a public source of information), not to suggest approval
or partnership. A machine or format name tells which files the program reads
and writes; it does not mean that the maker tested or approved the program.
ShokujoDX is an independent clean-room project: no code,
assets or file samples come from closed-source embroidery software, and the
documentation does not name the commercial programs that it compares features with.

## License

ShokujoDX is free software under the
[GNU General Public License v3.0 or later](LICENSE). The licenses of the
bundled fonts and the third-party crates are in
[data/licenses](data/licenses) and next to each font in `data/fonts`.
