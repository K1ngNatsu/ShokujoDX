# ADR 0383: Ways to start

Date: 2026-12-28 · Status: Accepted (the owner: "finish out the Help and
tutorials that remain not done yet"). P19 Part 1 Milestone 6.

## Decision

1. The start page asks one time what the user wants to do: sew at home, work
   in a shop, or change from another embroidery program. Each answer puts
   its lessons and topics on the page. "Show everything" is an answer too,
   and the choice can change at any time. A user with an answer does not see
   the question again (`Settings::start_way`).
2. The topic "If you know another embroidery program" has a table of what a
   user calls a tool and its name here. The search of the commands
   (`data/search-words.toml`) knows the same words; a test types each word of
   the table and wants our command.
3. The words are the usual words of the trade. A name of a program, or a word
   that only one maker uses for a tool, is not in the list or in the
   repository.
4. The entries of **What Is New** of versions that are out have links to
   their topics.
