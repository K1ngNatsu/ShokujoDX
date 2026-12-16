# ADR 0238: Windows packages in the Microsoft Store

Date: 2026-12-16 · Status: Accepted (the owner, 2026-12-16). Adds to
ADR 0062. The plan: `docs/design/store-plan.md`.

## Context

The Windows packages have no signature, so Windows shows a warning and
the publisher "Unknown" (ADR 0062). The SignPath Foundation did not
accept the project yet (2026-12-07). The other ways to sign that were
checked on 2026-12-16:

- **Azure Artifact Signing**: about $9.99 a month; signs in GitHub
  Actions with no hardware; for individuals only in the USA and Canada;
  the certificate shows the legal name of the owner.
- **A certificate for a year** (from about €69 for the first year of an
  open source certificate to about $290): since March 2026 a code
  signing certificate is valid for at most about 460 days, and its key
  must be on a hardware token or in a cloud service that asks for a code.
  So GitHub Actions cannot sign: the owner signs the files on a computer
  at each release.
- **The Microsoft Store**: the registration of an individual developer
  is free (since 2025-09-10), and the Store signs the MSIX packages that
  it gives, hosts them and gives the updates.

The owner does not want a cost for each month.

## Decision

- Give the Windows program also through the Microsoft Store, as an MSIX
  package (the plan has five milestones).
- The Store product is free. Its license terms are the GPL-3.0-or-later
  (a link to `LICENSE`), not the standard terms of the Store, and its
  listing links to the source.
- The package turns the update check off through `install.ini`
  (`update::INSTALL_FILE`); the Store gives the updates.
- The installer and the portable zip on GitHub stay without a signature.
  Apply to the SignPath Foundation again when the project has more
  attention (ADR 0062).

## Consequences

- A user who installs from the Store gets no warning from Windows. A
  download from GitHub still gets the warning; the README gives the
  Store first for Windows.
- Each release has one more step (the submission) and waits for the
  certification of the Store (hours to a few days) before Store users
  get it.
- The listing of the Store is in the four languages of the program and
  names no closed-source embroidery program (the same rule as for the
  repository).
- The license, the repository and the rules of development do not
  change.
