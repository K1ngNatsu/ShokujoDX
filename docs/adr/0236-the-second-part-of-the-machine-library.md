# ADR 0236: The second part of the machine library

Date: 2026-12-16 · Status: Accepted

## Context

Users asked the owner for more machines in the Machine list, first more
Brother machines (by name), then machines of other makers. The library of
ADR 0099 had 41 profiles: six of them Brother machines. Rule 3 of the
spec forbids data from closed-source embroidery programs; the makers
publish the field, the needles and often the speed and the formats of
each machine.

## Decision

- **More machines, with the rules of ADR 0099.** Each value comes from
  the maker's product page, brochure, spec sheet or manual (else a dealer,
  named in the comment); a value that no maker page confirms is marked
  UNVERIFIED in `data/machines.toml`. The research date is 2026-12-16.
  Machines that the maker marks as discontinued stay in the library when
  users still have them (for example the Brother PE800 and SE600). A
  model with only a search excerpt of a maker page (no page that could be
  read) is not in the library.
- **81 machines.** Brother 27 (the PE, SE and NS machines of 4 x 4 and 5 x
  7 in, the NQ machines of 6 x 10 in, DreamWeaver, Expedition, Stellaire,
  Dream Machine, Luminaire and Aveneer, the Skitch, and the PR machines
  PRS100, PR1X, PR670E, PR680W, PR1050X and PR1060W); Baby Lock 23; Janome
  7; Elna 6; Bernina 7 and bernette 1; Husqvarna Viking 5; Pfaff 1; Singer
  1; Tajima 1 (the SAI) and Ricoma 2 (EM-1010, MT-1501). The library has
  122 profiles now.
- **Formats.** A profile lists the formats that the maker names and the
  program writes (Brother and Baby Lock: PES and DST; the Husqvarna
  Viking and Pfaff guides: VP3, PES, JEF, EXP, XXX and DST; Bernina: EXP,
  DST, PES, JEF and XXX, with no PES for the PRO machines, as their
  brochure).
- **Speed.** The embroidery speed of the maker where the maker gives it
  ("Sewing Speed Range (Frames)" on the Brother pages is the embroidery
  speed), else the speed of a machine of the same family, marked
  UNVERIFIED.
- **The fields of multi-needle models are wide.** The Brother pages give
  sizes as width x height ("5" x 7"" is the frame "18 cm (H) × 13 cm (W)"
  in the box), and the PR pages give "12" x 8"" and "14" x 8""; the PR1X
  page gives "300 mm (W) × 200 mm (H)", the Baby Lock guides "360 mm (W) ×
  200 mm (H)", Tajima "D:200mm W:300mm". The profiles of the Brother
  PR1055X and the Baby Lock Venture and Valiant had their fields upright
  and now have them wide. The machines with one needle keep their fields
  upright (ADR 0034). A test checks the multi-needle models.
- **New hoop sizes** in `data/hoops.toml`: the fields 297 x 465, 260 x
  400, 260 x 360, 230 x 300, 200 x 260, 180 x 300 and 170 x 200 mm, the
  squares 240 x 240 and 140 x 140 mm, the wide fields 300 x 200, 310 x 210
  and 500 x 360 mm, and three cap frames that a maker names (Baby Lock 360
  x 60 and 130 x 60 mm, Tajima SAI 300 x 75 mm).
- **No new limits.** Melco (16 needles) and ZSK (18 needles) stay out: a
  profile has at most 15 needles (the codes of U01, ADR 0063). The full
  field of the brand profiles (360 x 500 mm, upright) does not change
  here; Tajima and Ricoma give it wide, and the owner's Tajima can show
  the side first.

## Consequences

- The Machine list is about three times as long. It stays in the order
  of brands and names (`my_machines::machine_menu`). A step that helps
  users find their machine is an open proposal for the owner
  (`docs/design/open-work.md`). (Done by ADR 0239.)
- A design that was saved on the PR1055X, the Venture or the Valiant keeps
  its hoop. A change to one of these machines now picks a wide hoop.
- The cap frames of the Brother PR machines are not in the library: the
  pages say only that a cap frame can be used. The user adds a cap frame
  in Design > My Hoops.
