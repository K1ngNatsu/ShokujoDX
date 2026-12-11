# ADR 0199: Many trims offer fewer small areas

Date: 2026-12-10 · Status: Accepted (the owner's request of 2026-12-10:
the second of five fixes of the picture tools, busy art that makes too
many objects and trims).

## Context

A drawing with ten colors (a figure with many hair strands, 100 mm) made
232 objects and 129 trims in Picture to Design. Of the trims, 31 were
between the letters of its text (normal for lettering), 18 in line art,
and 68 between objects of one color, a median of 15 mm apart. The stitch
plan already hides travel under the colors that sew later (ADR 0082, with
a search through the covered cells), so these trims had no cover. 96 of
the objects had a box under 4 mm².

For more than 30 trims, the Finish step offered less detail (1.5 times
the pixel). On this drawing that gave 169 trims: the specks stay as they
are, and a coarser picture has more small areas at its soft edges. With
specks that grow with the pixel it gave 140. Larger specks at the same
detail gave 117 (1 mm²), 106 (2 mm²) and 88 (4 mm²). On logos with text,
less detail loses the small letters (ADR 0195), and their trims are
mostly between letters.

Two other ways were tried and left out:

- **Fills under the line art.** Each pixel of a line went to the nearest
  area that is not a line, so the parts of a color that lines cut apart
  were one area, and the lines sewed on top. On the drawing: 187 objects
  and 120 trims, but the satins along the hair strands became large
  tatami fills, which lose the look of the strands, and a logo got three
  trims more.
- **A shorter order in each color.** The stitch step already takes the
  nearest area next, as Shortest order does.

## Decision

- **The check of many trims** (`wizard::checks_of`) counts the fills and
  satins smaller than **Small areas under** (`SmartSpec::small_mm2`,
  4 mm²; `wizard::area_mm2`). With `SMALL_AREAS` (10) or more, and specks
  smaller than that, it says how many small areas sew apart, and its
  button removes them (`Fix::Specks` of that size). The detail stays, so
  thin parts and small text keep it.
- **Else, less detail** only for a picture with no lettering; with
  lettering, the check has no button.
- **Less detail makes the specks larger with the pixels**
  (`smart::SPECK_PX` × pixel², if larger), so the button does not make
  more small areas.

## Consequences

- On the drawing, the button gives 88 trims (from 129) and 180 objects;
  the many thin hair strands become fewer, larger areas, and the eyes and
  the face stay. The owner chooses it on the Finish step.
- The two logos with 33 and 32 trims (mostly between letters) get no
  button that loses their text.
- No snapshot changes: the stitch step does not change.
- Tests: `wizard::tests::many_small_areas_that_sew_apart_get_the_fix_of_fewer_specks`
  (48 dots of 3.1 mm², 8 mm apart: the fix is specks of 4 mm², not less
  detail; it failed with the check of before) and
  `the_finish_step_checks_the_result_and_fixes_it` (less detail sets the
  specks to `SPECK_PX` × pixel²).
