---
id: files-and-output
title: Files and output
group: production
keywords: open, save, project, embproj, backup, recover, crash, import, export, machine file, format, dst, pes, vp3, usb, stick, send, email, zip, output design, worksheet, approval sheet, pdf, print, picture, png, svg, csv, barcode, thread color files, inf, edr, col, batch, queue, exports, thumbnail, icon, explorer, finder, open tabs, restore tabs, one program, new window
---
# Files and output

## Projects and machine files

- A **project** (`.embproj`) keeps all objects and settings. **File >
  Save** ([Ctrl+S](key:Save)) saves it; **Save As** saves it with a new name.
- A **machine file** (DST, PES, VP3 and others) has only the stitches,
  the colors (in most formats) and the machine functions. Keep the
  project to make changes.
- **File > Open** opens a project, or a machine file as stitch objects.
  The program reads about 40 machine formats; see [File
  formats](file-formats).
- **File > Recent designs** opens a design that you used before.
- **File > Close** and **Close All** close designs. The program asks
  first for each design with changes.

## Backups

The program saves a backup of each design with changes every 2 minutes
(**Options > Automatic backup**). If the program stops, the **Recover Designs** window shows the backups at the next start. A crash report goes
to the `crashes` folder of the settings; **Help > About** shows where it
is.

## Open tabs and one program

When you quit, the program keeps the open designs with their changes
that are not saved, and asks nothing. At the next start, the tabs open
again, with the same tab in front and the same view (**Options > Open
tabs**). Two designs side by side come back side by side. After a crash, the **Recover Designs** window shows the backups
as before.

A file that you open while the program runs (a double-click, **Open
with**, the command line) opens in a new tab of that program, and the
program comes to the front (**Options > Files**). To start a second
program, start it with `--new-window`.

## Export a machine file

**Output > Export** ([Ctrl+E](key:Export), or File > Export Machine File) writes the
stitches for the machine. The window shows the **Format** (the format of
the machine is the default), the hoop, the size, the stitches, colors,
trims and stops, the colorway and the sew time.

| Format | Machines |
|---|---|
| DST | Tajima, most multi-needle machines |
| VP3 | Husqvarna Viking, Pfaff |
| PES | Brother, Babylock |
| PEC | Brother (the machine part of PES) |
| EXP | Melco, Bernina |
| JEF | Janome |
| XXX | Singer |
| TBF | Tajima, with needles and colors |
| TAP | Happy |
| U01 | Barudan, with the slow function |
| HUS | Husqvarna Viking (a test) |
| SEW | Janome (a test) |

![The Export Machine File window](to-machine-export)

## Send to USB

- **Output > Send to USB** writes the design in the format of the
  machine to the USB stick of the machine, and reads it back to check it.
  The first time, choose the stick and the folder.
- **Output > Send to Another Stick** chooses the stick and the folder
  again. The program keeps them for each machine.

## Send by email

**Output > Send by Email** puts the machine file, the project and a
picture in one zip file next to the design, and opens the mail program.
Attach the zip file to the message.

## Output design

**Output > Output Design** makes all the files of production in one step,
in a folder:

- the **Machine files** (one or more formats) and the project file; a
  design in hoopings gets a machine file for each hooping (name_1,
  name_2, …);
- the **Production worksheet** and the **Approval sheet** (PDF), with a
  **Barcode on the worksheet** if you want one, and the **Paper** size;
- the **Colorway sheet** (PDF): a picture and the threads of each colorway;
- the **Color films** (PDF): a picture for each thread, in sew order. The
  thread of the picture has its color, the other stitches are faint;
- the **Design picture** (PNG, with the 3D thread look if you want) and
  (SVG);
- the **Design properties** (CSV);
- **Thread color files** (INF, EDR, COL) for DST and the other formats
  with no colors;
- the **Rhinestone template** (SVG, PDF), for a design with stones.

Three buttons at the top choose the files: **For my machine** (the machine
files and the project file), **For the shop** (also the worksheet and a
picture) and **For the customer** (also the approval sheet and a picture).
**Details** has all the files one by one. The program keeps your choice for
the next time. The work goes in the queue; the **Exports** panel shows it,
so you can go on working. See [Tutorial: production
output](tutorial-output).

### File names and saved profiles

- **Details** also sets the names: **Text before the names**, and a
  **Running number** after the name or in place of it. The program counts
  up, and it passes the numbers of files that are in the folder. The
  project file keeps its own name.
- **Profile** at the top keeps the settings of the window with a name, for
  example one for each machine. **Save As** makes a profile; it keeps the
  files, the names and the folder. A "*" shows that the settings are
  different from the profile.
- **Output > Output Now** makes the files again with no window, in the
  folder of the profile or of the last output.
  The design stays in its own file, and the folder gets a copy of it.

### A part of the design

**Design** in the Output Design window and in **Export Machine File**
chooses the **Selected objects**, **Only the embroidery** or **Only the
rhinestones**, for example to sew one name again. The part sews at its
place in the hoop. The project file is not written for a part.

## The worksheet and the approval sheet

**Output > Print Preview** shows the **Production worksheet** and the
**Approval sheet**, page by page. **Notes for the worksheets** adds text,
for example the job, the customer, the fabric and the needle. **Save
PDF** writes the sheets; to print, print the PDF from a PDF viewer.

The buttons at the top show two more sheets: the **Colorway sheet** and the
**Color films**. A colorway prints if **On the sheets** is set for it in
the Threads panel.

The worksheet has the size, the stitches, the sew time, the hoop and the
place of the design, each color and stop, the fabric, backing and topping,
a picture, and the order of work for rhinestones.

If the design has a product (**Output > Product**), the approval sheet
has a second page with the design on the product: one side, or the
front over the back if **Both sides in the picture** is set. To make the
approval sheet with no product page, clear **With the product** in
Output design.

![The product page of the approval sheet](quote-approval)

## Your company on the sheets

**Output > Report Settings** has the settings for all the sheets of all
designs:

- **Company**, **Address** and **Logo**: they come at the top of the
  worksheet, the approval sheet and the quote. The hooping sheet, the
  templates, the chart and the catalog have the name of the company in
  their top margin.
- **Terms**: on the approval sheet and the quote, over the lines to sign.
- **Paper**: Letter or A4.
- **Details**: the parts that print (for example no **Price** or no
  **Files**), **All colorways**, and the **Barcode text**. The barcode text
  can have fields, for example `{order}/{customer}`; the arrow beside it
  adds them. Empty, the barcode has the order number, else the file name.

### Files of another design

The program does not write over the files of another design. **Output
Design**, **Output Now** and **Output Hoopings** ask you first: give
another name, or permit the program to replace the files. A part and
**Batch Output** take a free name, for example "rose part 2" or
"rose (2)". The program remembers which files it wrote for each design,
also after a new start. A file that another program changed since then is
not one of them.

## Batch output

**Output > Batch Output** makes the files of Output design for many
project and machine files at once. The design library can output the
selected designs too.

## Other files

- **Output > Save Picture**: a PNG picture of the whole design, of the
  current view, or of an area that you drag on the canvas.
- **Output > Export SVG**: the design picture as SVG, the stitches as
  lines in the thread colors, at real size.
- **Output > Export Outlines**: the shapes as SVG, PDF, EPS, DXF or EMF.
- **Digitize > Cutter File**: the cut lines of the appliqué pieces (SVG,
  DXF): the cutting line with its distance, or the outline.
- **Digitize > Pattern Sheet**: the appliqué pieces at full size on paper,
  with numbers (PDF).
- **Specialty > Template**: the rhinestone template (SVG, DXF, PDF).
- **Specialty > Chart**: the cross-stitch chart (PDF).
- **Hoop > Hoop Template**: the hoop field at full size (PDF).

## Pictures in the file manager

After the install, the file manager (Explorer, Finder, the file manager
of Linux) shows the picture of each design file as its icon: projects and
machine files.

## Tips

- Check the format of your machine (the Machine list on the **Hoop** tab).
  Most home machines read only their own format.
- Check the folder on the USB stick. Send to USB uses the folder of your
  machine.
- See [Questions and problems](troubleshooting) if the machine does not
  read the file.
