# ADR 0284: Objects that sew inside another object

Date: 2026-12-27 · Status: Accepted (P26 Milestone 4).

## Context

An object sews after the object before it. To sew a small part in the middle
of a large one, the user had to split the large one, which then had two
shapes and two sets of settings. And Closest Join was a command for objects
that are drawn already.

## Decision

1. **The function `Object` at a stitch** (ADR 0280) of the host names the
   object that sews there. It has the anchor of the other functions: a place
   on the fabric, so it stays when the host changes. The object keeps its
   settings and its thread, and it stays in the list of the objects. Sew
   Objects Here puts it right after its host (item 7); in a branched object it
   comes right before its host (ADR 0285, item 5).
2. **An object sews one time.** `Design::inserted` gives the objects that sew
   inside another one: the first function that names an object counts. An
   object in itself, a circle and more than 64 objects in each other do not
   count: such an object sews at its place in the sew order. So a damaged file
   leaves no object out.
3. **The plan** sews the runs of the host up to the needle point, then the
   object, and then the host goes on at the same needle point. The stitches of
   the host are the same as with no object in it. The host then has more than
   one `ObjectSpan`. An object whose host does not sew, sews in the place of
   the host.
4. **No extra trim.** Into the object and back, with the same thread and the
   trim mode Auto, there are travel stitches up to 12 mm
   (`plan::INSIDE_TRAVEL_MM`), not only up to the trim distance: the host and
   the object cover most of the way. A longer way has a trim, and the command
   says so. Other trim modes work as between two objects.
5. A color change, a needle that is out and the other functions of the host go
   on after the object.
6. **After each change** of the design the functions whose object is not there
   any more go (`Design::settle_inserted`): a new object can get its id. A
   copy has the copy of the object in it, or none. When a command replaces the
   object with parts, the parts sew there (`Design::replace_inserted`); when it
   replaces the host with parts, the object goes to the part that is nearest
   (`share_functions`). Shortest Order and Cap Order move a host with
   all that sews in it.
7. **File version 1 stays.** A program that does not know the function leaves
   it out and sews the object right after its host: the same stitches in
   another order. That is why Sew Objects Here puts it there: it is on top of
   the host, as most of the time.
8. **Join While Drawing** is a switch of the editing settings
   (`EditSettings::join_drawn`, off at first): each new object of the draw
   tools gets Closest Join with the object before it, if both have the same
   thread. An end that the user set stays.

## Consequences

- A part of a design in another hooping than its host sews at its own place.
- Code that looks for the span of an object must take all of its spans.
- The Sequence shows the object in its color block in the list, with the text
  "sews inside". The number of colors that sew comes from the plan.
