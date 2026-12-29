# ADR 0397: The help is on the web, beside the web version

Date: 2026-12-29 · Status: Accepted (the owner: "publish the help website and
push it"). Goes on from ADR 0387.

## Context

The website of the help was made, but not published. GitHub Pages takes all
files of the site at one time, from `web.yml`.

## Decision

1. The address is `https://k1ngnatsu.github.io/ShokujoDX/help/`. `web.yml`
   makes the web version and the help (`help-site.yml`) at the same time from
   the same commit, puts them in one folder, tests them together
   (`tools/web-help.mjs`) and publishes them. A push to `trial/browser` does
   this. A run by hand with `practice` publishes nothing.
2. `help::HELP_ADDRESS` (it was `WEB_HELP`) has the address: the Help window shows **On the Web** under
   each topic. The link opens a new tab, because in the web version the same
   tab has the program with the open designs.
3. The service worker of the web version does not touch `help/`. The help is
   not a part of the offline program: the program has its own help.

## Results

- If the help cannot be made, the web version is not published, and the page
  that is on the web stays.
- The website shows the help of the last published web version. It can be
  newer than the program of the reader, and it says so.
