# ADR 0384: Other words for the help, and questions with no answer

Date: 2026-12-28 · Status: Accepted (the owner: "finish out the Help and
tutorials that remain not done yet"). P19 Part 1 Milestone 9.

## Decision

1. `data/help-words.toml` has the words of the help search for each language:
   small words that say nothing, groups of words with the same meaning, and
   words that users say for one section of a topic (`asks`). They were in the
   code for English only.
2. The test `the_first_answer_is_right` asks the questions of
   `help::tests::QUESTIONS` in the four languages. The first answer must be a
   section that answers the question.
3. A word that the help does not have counts as the words that are nearest to
   it: one typing error in a word of four letters or more, two in a word of
   eight. Such a word has less weight (0.6). Accents and German letters do not
   matter ("tamano", "groesse"). A list of links ("Next") is no answer.
4. A question with no answer, or with **This Is Not the Answer**, goes on a
   list in the settings file (at most 100). The Help window shows the list;
   the user can copy or clear it. The program sends nothing.

## Consequences

The questions of the test are written by us, not by testers. The exit test
of the plan needs twenty questions of testers: it is open.
