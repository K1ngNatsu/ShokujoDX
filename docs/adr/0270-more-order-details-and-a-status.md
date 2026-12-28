# ADR 0270: More order details, names for color blocks and a status

Date: 2026-12-26 · Status: Accepted (P28 Milestone 1). It adds to ADR 0065.

## Context

A shop needs more of an order than ADR 0065 keeps: who to call, who sold
it, the number of the customer, and the pieces of each garment color and
size. The person at the machine wants to read "leaves", not "Moss green
1147". And nobody could see if a design is ready to sew.

## Decision

1. **The name of a color block is a value of the thread** (`Thread::part`).
   Each color block takes the name of its thread. It is not a part of the
   look (`ThreadLook`), so all colorways have the same name. A thread that
   sews two parts can be split (Split Thread) to give each its name.
2. **The new order fields** (contact, sales person, reference, order date)
   are in `OrderInfo`. The file has them only when they are set.
3. **The table of colors and sizes** (`OrderInfo::colors`) has a count for
   each size in each row. The fields of before keep the sums:
   `OrderInfo::cleaned` writes the sum of each size in `sizes` (or the sum
   in `quantity` with no sizes) and the names of the colors in
   `garment_color`. So the quote, the threads to buy, the CSV and an older
   program have the right numbers with no change.
4. **The status is a value of the design** (`Design::status`), with five
   steps: requested, in work, in review, approved, sent to production. It
   is not in the order, because a design can be in work with no order. The
   program does not change it by itself. Templates have none.
5. **Tags** (`Design::tags`) are words for the library.
6. **The CSV of the design properties** gets the new columns after the ones
   of before, and only if a design of the file has one of the new values.
   The files of a shop that does not use them stay the same.
7. **Long texts on the sheets.** A value that is too long for the page ends
   with "…", a word that is longer than a line goes on in the next line,
   and the table goes on under itself or on the next page.

## Consequences

- An older program opens the design and drops the new values when it saves
  it. The sums stay right.
- The worksheet has a row more for a color block with a name.
- Tests: `emb_model::order`, `emb_model::colorway` and
  `the_sheets_show_the_parts_the_status_and_the_table`.
