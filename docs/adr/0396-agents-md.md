# ADR 0396: AGENTS.md has the rules for coding agents

Date: 2026-12-29 · Status: accepted (the owner's request of 2026-12-29).
Changes the name of the file of ADR 0237.

## Context

The rules for all work and the index of the notes were in `CLAUDE.md`. Only
one coding agent reads a file with that name. The owner wants that different
agents can work on the project and review it.

## Decision

- The file is `AGENTS.md`, at the root of the repository. Many coding agents
  read a file with this name.
- There is no `CLAUDE.md`. Claude Code reads `AGENTS.md` from version
  2.1.277, but only if no `CLAUDE.md` and no `CLAUDE.local.md` is in the
  folder of the project or in a folder above it. Do not add one: it hides
  the rules.
- The section of the spec has the name "Instructions for coding agents".
- The older ADRs and audits keep the old name: they are a record.

## Results

- Each agent gets the same rules from one file.
- An older version of Claude Code reads no rules. Update it.
- `docs/help/agents.md` is a help topic, not a file of rules. On Windows and
  macOS the case of a file name does not count, so an agent that reads a file
  in `docs/help` can also load that topic. It has no rules, so this does no
  harm.
