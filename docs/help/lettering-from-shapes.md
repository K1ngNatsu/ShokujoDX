---
id: lettering-from-shapes
title: Lettering from shapes
group: design
keywords: logo, logo text, text outlines, outlines, shapes, vector text, letters, no font, convert text, satin letters, lettering from shapes
---
# Lettering from shapes

The text of a logo is often shapes with no font: outlines in an SVG, PDF
or EPS file. **Lettering > Lettering from Shapes** makes lettering from
these shapes. The lettering engine sews each shape as it sews a letter of
a font: it splits the letter into strokes, makes satin columns along the
strokes, and finds a sew order with few trims.

## Make lettering from shapes

1. Import the logo (**File > Import Artwork**), or draw the letters as
   fills.
2. Select the fills, satin columns or vector shapes of the text. Do not
   select the other parts of the logo.
3. Click **Lettering > Lettering from Shapes** (also in **Artwork >
   Convert**). A small window shows the progress. Click **Stop** to keep the shapes as they are.
4. The shapes become lettering objects. Each lettering object sews in the
   place of the first of its shapes, with the thread of the shapes.

**Undo** gives the shapes back.

## How the program finds the letters

- Each separate shape is a letter. A small shape over or under a letter
  (the dot of an "i", an accent) is a part of that letter. A shape in a
  hole of a letter (the dot in a zero) is also a part of that letter.
- Letters with strokes of about the same width are one lettering object.
  Text of a different size (a line of small text under a large name)
  becomes a second lettering object.
- Shapes of different threads or colors become different lettering
  objects.
- The satin columns of a thread are one area together, so the columns
  that **To Satin** or **Picture to Design** made of a letter are one
  letter. The selected runs in that area (the travel between the
  columns) go with them.
- A shape with no area (a line) is not a letter. It stays as it is.
- The height of the lettering is the height of its capitals (or of its
  tall letters) over the baseline. The baseline is the line that the
  letters sit on: the tails of g, p and y go under it, also in a word
  where most letters have tails. A comma under the line is a letter of
  the line.
- The lines sew one after the other, from the top. Each line after the
  first sews from its end that is nearer the end of the line before it.
  Thus a line under a line that ends at the right sews from right to
  left, and the needle does not go back across the logo.

## Change the lettering

Lettering from shapes has the settings of all lettering: the height, the
stitch type (**Automatic**, **Satin** or **Fill**), the underlay, the pull
compensation, **Bold** and **Italic**, the envelope, mitre corners and
knockout. You can move, turn and scale single letters. The letters stay
where they are in the logo.

It has no text and no font, so you cannot type in it or change its font.
The object list shows "Lettering from shapes".

## Make the letters again

A design keeps the letters of the version of the program that made them,
so it sews the same after an update. A newer version can make better
letters (for example, fewer trims between the letters). To get them,
select the lettering and click **Lettering > Make Letters Again** (also in
the object menu).

- The letters stay where they are, with their settings and the changes
  of single letters.
- A small window shows the progress. Click **Stop** to keep the letters
  as they are.
- If no letter changes and the lines sew in the same order, the design
  does not change.

**Undo** gives the letters of before back.

## Japanese text

The program does not know which characters the shapes are. If the text
is Japanese (kana and kanji), select the lettering and select **Japanese
text** in Object Properties. The program makes the letters again with
the steps of Japanese letters: the ends of the strokes stay in the
shapes. Clear it to go back to the steps of Latin letters.
**Make Letters Again** keeps the choice.

## Tips

- In **Automatic**, very narrow strokes sew as runs and very wide strokes
  as tatami, as in lettering of a font. A letter that the columns do not
  cover well sews as a fill. Use **Satin** to sew all letters as satin
  columns.
- If one letter does not look right, give it its own stitch type: select
  the lettering, use the **Reshape** tool, click the diamond of the letter,
  and set **Stitch type** in Object Properties.
- Text that is still text in the file (not outlines) is not imported.
  Convert the text to outlines (paths) in your drawing program first.
