# ADR 0394: A Japanese font for the windows of a page

Date: 2026-12-28 · Status: Accepted.

## Context

The font of the program has no Japanese characters. The desktop program takes
a font of the computer (`icons::cjk_font`). A page cannot: the web version in
Japanese showed a box for each character, and so did Japanese text that the
user typed.

## Decision

1. The repository has `data/fonts/ui/noto-sans-jp-1.ttf`: Noto Sans JP (SIL
   Open Font License 1.1, from the public repository of Google Fonts), the
   weight 400 with the 6,987 characters of JIS X 0208 and of our Japanese
   texts. `tools/make-ui-font-ja.py` makes it. It is 2.2 MB, and 1.3 MB on its
   way.
2. It is a part that comes when it is needed (ADR 0392): before the first
   picture if the language is Japanese, else with the first Japanese text in
   the name, the objects or the lettering of a design, or from the keyboard.
   It stays in the browser.
3. The desktop program does not have it in it and does not change.

## Consequences

- A visit with no Japanese text downloads nothing more.
- Chinese and Korean characters outside of JIS X 0208 still show as boxes in a
  page.
- A browser keeps a part by its name: a changed font gets the next number.
