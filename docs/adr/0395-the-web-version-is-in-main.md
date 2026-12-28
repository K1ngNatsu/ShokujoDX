# ADR 0395: The web version is a part of the main branch

Date: 2026-12-28 · Status: accepted

## Context

The web version was on a branch of its own (`trial/browser`): each change of
the program needed a merge and a check there. The owner asked for the finished
web version on 2026-12-28 and for one project with it.

## Decision

1. The code of the web version, its page (`web/`) and its tests
   (`tools/web-*.mjs`) are in main. The CI builds the page, runs clippy for
   wasm32 and runs a short set of tests in browsers.
2. The desktop program stays as it is: what is only for a page has
   `cfg(target_arch = "wasm32")` or is in `emb-app/src/web/`, and its crates are
   only for that target.
3. The page does not change with each commit. A push of main to the branch
   `trial/browser` publishes it (`web.yml`), or a release does it, if the owner
   turns that on (the repository variable `PUBLISH_WEB`).

## Consequences

- A change that a browser cannot do fails in a test or in the CI, not at the
  next merge.
- New code follows the traps in `docs/design/notes/web.md`.
- The branch `trial/browser` has no commits of its own any more.
