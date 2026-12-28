# ADR 0391: Long work of the page runs in a worker

Date: 2026-12-28 · Status: Accepted.

## Context

`background::spawn` starts a thread on the desktop. A page has no threads on
stable Rust, so the trial ran each job at once, and the screen stopped.

Three ways were possible:

- **Shared memory threads.** They need the nightly compiler (a standard
  library with atomics) and two headers of the server. GitHub Pages has no own
  headers. Not possible.
- **Work in steps over frames.** Good for work that has steps (the lay of the
  3D surface and the tiles have them). The stitch plan, Recognize Objects and
  the letters are deep calls; to cut them in steps means to write them again.
- **A second copy of the program in a worker**, with messages. The input and
  the result are copies.

## Decision

1. A long job is a `background::Task`: a struct with its input, a name and a
   `run`. On the desktop `background::start` runs it in a thread with no copy.
   In a page it packs the input with MessagePack (`rmp-serde`), sends it to the
   worker, and unpacks the result. The worker is the same compiled module, so
   the browser does not compile it again, and the stitches are the same.
2. There are two workers. One makes the stitch plans and keeps its
   `StitchCache` (the objects have the revisions of the page), so a plan after a
   change of one object makes only this object. The other does the rest. A
   worker starts with its first task.
3. Stop ends the worker, and what it made is lost. The next task starts a new
   one. (A preview of Picture to Design that is old stops in this way too.)
4. A result comes with the state of the design that it was made for, as on the
   desktop; a result for another state or another tab is not used.
5. A small plan (the last one took 30 ms or less) stays on the page: a message
   there and back would be slower.
6. A command that needs its answer to go on (Recognize Objects) shows a window
   with a spinner and Stop (`web::ask`). The keys do nothing behind it, and an
   answer for another design or another state is not used.
7. The lay of the 3D surface and the tiles stay in steps on the page. A
   change of many objects is laid in steps too.

8. If no worker starts, the page does the work itself: the screen stops, but
   nothing is lost. If a worker stops with an error, a new one tries a stitch
   plan one time more, then a message says it. The page itself does not try it:
   the same error would stop the program.
9. The page gets the files of the worker (`worker.js`, `emb-app.js`) when it
   starts and keeps them. A worker can start much later, when the server has a
   newer version whose files do not fit to the program of the page.

`rmp-serde` (MIT) is a dependency only for wasm32, and for the tests on the
desktop, which send each design of the test corpus through the messages and
compare the plans.

## Consequences

- A second and a third copy of the program use memory (each about its data
  and its work).
- A type that goes into a task needs serde. A field that serde skips would be
  lost: the test over the corpus finds it.
