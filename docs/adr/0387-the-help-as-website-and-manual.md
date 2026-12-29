# ADR 0387: The help as a website and a manual

Date: 2026-12-28 · Status: Accepted (the owner: "finish out the Help and
tutorials that remain not done yet"). P19 Part 1 Milestone 7. Step 7 is
replaced: the site is published (2026-12-29, ADR 0397).

## Decision

1. One command writes both from the topics of the program, in the four
   languages, to `target/help-site`:
   `cargo test --release -p emb-app -- --ignored write_help_site --nocapture`.
   It is test code (`help_site/`), as the pictures of the windows are, so the
   program does not get larger and there is no second reader of the Markdown.
2. The site is plain HTML, one style file and one script. All links are
   relative: it works in a folder beside the web version of the program, and
   from a folder on a disk. It loads nothing from another server and has no
   cookies and no counters.
3. The search is the search of the program: the program writes its index, and
   `site.js` has the same steps. When Node.js is there, the command asks the
   questions of the help test in both and wants the same first answers.
   The index has more than 1 MB: it loads with the first use of the search
   field, not with each page.
4. The pictures of the samples are JPEG files, and a table has small ones: the
   page of the stitch types is 1 MB, not 15 MB.
5. The site and the manual say that they can be newer than the program of the
   reader.
6. The manual is a PDF by `emb_render::pdf`, which gets marks (the list of the
   topics at the side of a reader). A link has the number of its page. The
   ribbon tabs and the list of changes are not in the manual.
7. Nothing is published. The CI has a job that makes the site by hand
   (`workflow_dispatch`) and keeps it as a file to download. To publish it,
   the owner decides, and `web.yml` puts the folder in `target/web/help`
   before its upload: GitHub Pages takes the whole site as one file from that
   workflow (there is no branch with the site), so a folder that something
   else puts there goes away with the next web version. Then
   `help::WEB_HELP` gets the address. Then the Help window shows **On the Web**
   for each topic. Until then the constant is `None` and there is no link.

## Consequences

The Japanese text of the manual uses a standard font of the PDF reader that
is not in the file (ADR 0111).
