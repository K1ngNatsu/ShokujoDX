---
id: cutwork
title: Cutwork
group: specialty
keywords: borer, boring, knife, cutwork, cut, cutting needle, blade, kit, bernina, brother, baby lock, husqvarna, pfaff, janome, richelieu, eyelet, cut spacing, needles
---
# Cutwork

Machines with a cutwork kit (four needles with blades) cut the fabric
inside a design, for example for Richelieu work or eyelets.
**Specialty > Cutwork** makes the selected lines into cut lines.

## Make cut lines

![Cutwork](sample:try-cutwork)

1. Draw the lines where the fabric is cut (Digitize > Line).
2. Select them, then click **Specialty > Cutwork**.
3. Choose the **Kit**: Bernina; Brother and Baby Lock; Husqvarna Viking
   and Pfaff; Janome. The program takes the brand of the machine of the
   design when it can.
4. Set the **Cut spacing**: the distance between two cuts of the needle
   along the line.
5. Click **Make Cut Lines**.

## How the cut lines sew

- Each blade cuts in one direction (level, `/`, upright, `\`). Each part
  of a line goes to the needle whose blade has its direction.
- Each needle is a color, named for example "Cutwork needle 2 (/)", so the
  machine stops to change the needle.
- The cut lines have no lock stitches, and the needle lifts between the
  parts.

## A cutwork design

1. Sew a running line round each cut first, so the fabric does not move.
2. Sew the cut lines.
3. Sew a satin border over the cut edge after.
4. Leave small gaps in a cut line where a cut piece must stay on the
   fabric.

## A borer (test)

Some multi-needle machines have a borer: a knife on a needle bar, for
eyelets and other holes. This part of the program is a test: no borer has
sewn a file of the program yet.

1. Tell the program which needle bar has the borer: **Hoop > Machine
   Settings > Machine Files > Borer (test)**. No thread goes on this
   needle.
2. Keep **Offset in the file** at 0 if the machine moves the frame for the
   knife (the usual case, often 12 mm). If the machine is set to take the
   data as it is, type the distance from the needle to the knife. This is
   for DST and TBF files.
3. Select the lines and click **Specialty > Cutwork**. The kit is **Borer
   (test)** when the machine has one. Click **Make Cut Lines**.

The lines stay at their place in the sew order. They are one color with
the name Borer, with no lock stitches and no trims. The borer starts at
this color and stops at the next one. **Group by Color** and a design with
all the names of a list also keep each cut between the stitches before it
and after it, so no cut goes through a border.

Only **DST** and **TBF** (Tajima) and **U01** (Barudan) files can use a
borer. A TBF or a U01 file has the needle. For a DST file, type the needle
sequence of **Hoop > Needles** or of the worksheet on the machine. It has an
entry for each stop too, for example "1, 1 (stop), 4, 2".

If the machine or the format cannot use a borer, the cut lines are not in the
file: a needle must not sew them. Design Info and the export tell you so. This
is also so for a machine with one needle and with **Stop at a color change**.

Test the file on scrap fabric first, with the hand near the stop button.

## Not tried on a machine

How each machine finds the cutting needles in its file is not public,
and the files are not tried on a machine yet. Test them on scrap fabric
first.
