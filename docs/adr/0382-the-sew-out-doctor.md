# ADR 0382: The sew-out doctor

Date: 2026-12-28 · Status: Accepted (the owner: "finish out the Help and
tutorials that remain not done yet"). P19 Part 1 Milestone 4.

## Context

A user sees a problem on the fabric ("there are gaps"), not a value of the
design. The troubleshooting topic has the causes, but the user must look for
them in the design.

## Decision

1. **Help > Sew-out Problem** (`doctor.rs`) asks what the user sees: 14
   problems in plain words. For each one it looks at the open design and
   lists the causes that it finds, with the objects.
2. The checks are those of the program: the settings of the fabric, Design
   Info, the density map, the locks and the trims. The doctor has no limits
   of its own that say something else than these.
   Lettering is checked by the parts that sew: letters of columns by their
   columns, letters of fills by their fills. Small letters keep their light
   underlay, and puff is not split. A design with no objects (a stitch file)
   gets only advice that it can follow.
3. **Show** selects the objects. A correction is one undo step. It changes
   only the objects of the cause, and no locked or hidden object. If the
   program cannot correct the cause alone, the row has a button for the
   command that helps.
4. A second list has the causes that are not in the design (needle, backing,
   tension), because many sew-out problems are not problems of the file.
5. "No cause in the design" is an answer too. The doctor does not guess.

## Consequences

The causes come from the notes of the sew-outs and the topic
"Questions and problems". A tester with a machine must say if the first
cause is the right one: this is open (`docs/design/open-work.md`).
