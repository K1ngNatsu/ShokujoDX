# ADR 0280: Machine functions at a stitch of an object

Date: 2026-12-27 · Status: Accepted (P26 Milestone 1).

## Context

The machine functions (`Functions`: stop, trim, lock stitches, slow) are for
a whole object. For a stop, a trim or a color change in the middle of an
object, the user had to split it (**Split at Needle**). Then each part made
its own stitches: another direction of a fill, a new underlay, a new start.

The stitches of an object are not in the design: the program makes them
again after each change. So a function cannot have the number of a stitch.

## Decision

1. **`DesignObject::stitch_functions`** is a list of `StitchFunction`: a
   `StitchPlace` and a `FunctionKind` (`Stop` with a note, `Trim`, `Color`
   with a thread). It is not in `Functions`, which is a small `Copy` value for
   the full object. More kinds come later (Milestones 2 and 4; borers and
   frame-out in later phases).
2. **The place is a point on the fabric**, in design coordinates. It goes
   with each transform of the object. Two hints decide where the object sews
   more than one time at the point: `along` (the part of the object that sews
   before it) and `under` (it is in the underlay).
3. **The plan looks for the nearest needle point** each time
   (`plan::NeedlePoints::nearest`): in the same layer (underlay or not); of
   the points within 0.05 mm of the nearest one, the one with the nearest
   `along`. So a reshape, another density or another stitch type keeps the
   function. `emb_stitch::function_place` is the way back: from a record to a
   place.
4. **What the plan does there** (`Router::route_object`, `Builder::act`): the
   run is cut at the needle point. A stop writes the stop. A trim writes the
   lock stitches, the trim, and the lock stitches at the same point. A color
   change does the same with the color change of an ordinary block. The next
   object starts with its own thread. A function at the first needle point is
   before the object; one after the last point is not done, as the functions of
   the full object are for that. A change to the thread that is on the machine
   does nothing. `StitchPlan::functions` has the record of each function that
   the plan did.
5. **An object can sew with more than one thread.** `DesignObject::threads`
   gives them, `uses_thread` asks for one. All that counts colors uses the
   color changes in the records (`StitchDesign::threads`), not the objects:
   sheets, thread use, needles, times, films, files. The engine side is
   general: a `Run` can name its thread (`Run::thread`), for objects whose
   parts have threads of their own (P27).
6. **The commands that change objects keep the list**: copy and paste (with
   the threads), mirror, reverse, split, the knife, break apart, convert, cuts
   between hoopings, linked shapes and border traces. Where an object becomes
   parts, `share_functions` gives each function to the part that is nearest,
   and the parts after a color change start with that thread. Where objects
   become one (Join, Redwork, Branching of lines, Combine Appliqué, Weld,
   Exclude, Combine, Lettering from Shapes), stops and trims go along, and
   color changes go, as the sew order in the joined object is another: the
   message says how many (`Design::join_functions`). A copy of some objects
   has the copies of the objects that sew in them (`Design::settle_copies`):
   also the names of a list and the test swatches.
7. **Stops at one place** are one stop of the machine. Each note is on the
   sheets and in the stitch list (`StitchPlan` has one `PlanStop` for each).
8. **A locked or hidden object** does not change: the commands at the stitch
   cursor say so.
9. **The thread at the start and at the end** of an object are
   `DesignObject::first_thread` and `last_thread`. The last color change in the
   list is not always the last one to sew.
10. **Limits**: 500 functions for each object, notes of 200 characters on
   sheets. A place out of the range of a design is a damaged file.

## Consequences

- A test turns, stretches and reshapes an object: the stop is at the needle
  point nearest to its place each time.
- When an object gets smaller, a function whose place is outside goes to the
  nearest stitch at the edge. It is not removed.
- A color change inside an object that sews more than once in a color order
  (each part of an appliqué) is at the nearest needle point of all steps.
- Ink/Stitch files do not keep functions at stitches; the export says so. A
  machine file keeps them as its records.
