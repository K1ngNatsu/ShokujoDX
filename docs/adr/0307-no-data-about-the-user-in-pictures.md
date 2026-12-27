# ADR 0307: No data about the user in the pictures of a design

Date: 2026-12-27 · Status: accepted · Phase: audit of P29

## Context

A design keeps the bytes of its backdrop picture. A photo from a phone has
more in it than the picture: the place (GPS), the time, the camera and its
serial number, sometimes a small second picture or a film. The user sends the
design file to customers and to other shops, and does not know that this data
goes with it.

## Decision

- Each picture that the user adds loses this data before it goes in the
  design: a backdrop picture (from a file, a drop on the window or Replace)
  and the photo of a product. `emb_art::metadata::without_metadata` does it.
- **JPEG and PNG** keep the bytes of the picture itself, so there is no loss.
  A JPEG keeps its tables, its color profile and the parts that say how the
  colors are coded; a PNG keeps the parts that make the picture. All the rest
  goes: EXIF, XMP, IPTC, comments, texts, times, and what is after the end of
  the picture.
- **The turn stays.** A phone writes how it was held in the EXIF data. When
  the picture is turned, the new file has an EXIF part with this value only.
- **GIF, TIFF** and a file that is not as its format says become a PNG with
  the same pixels. **BMP** has no place for such data and stays.
- A picture of a fabric was made new already (ADR 0301), and a pasted picture
  has only pixels.
- The name of the picture is the name of its file, with no folder.
- **Old files stay as they are.** The program does not change the pictures of
  a design that it opens. Replace puts the same picture in with no such data.

## Consequences

- The program that opens with Edit in Another Program gets the picture with
  no place and time. The picture that comes back from it is made new.
- A color profile can have the name of its maker in it. It stays, as the
  colors need it.
