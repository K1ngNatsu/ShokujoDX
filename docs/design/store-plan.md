# Windows: the Microsoft Store

Date: 2026-12-16 · Status: Accepted (the owner, 2026-12-16: "Let's plan
for the Microsoft Store"). ADR 0238. Code signing: ADR 0062.

## Goal

Windows users can install ShokujoDX from the Microsoft Store. The Store
signs the package, so Windows shows no warning for it, and the Store
gives the updates. The installer and the portable zip on GitHub stay as
they are (no signature until a signing service accepts the project). The
program stays free and open source.

## What we know (2026-12-16)

- The registration is free for individual developers (Microsoft,
  2025-09-10). Partner Center checks the identity of the owner.
- A desktop program goes in the Store as an MSIX package. The Store signs
  the package; the submission needs no certificate of ours.
- The Store gives a product under the Standard Application License Terms
  of Microsoft, unless the product has its own terms (the field
  "Additional license terms": a URL or a text). The publisher agreement
  says that the publisher is responsible for the terms of open source
  licenses. So the product gives the GPL-3.0-or-later (a link to
  `LICENSE`) and a link to the source (the repository).
- The manifest can register a thumbnail handler: `desktop2:ThumbnailHandler`
  under a file type association of a full-trust application, with the COM
  class in a `com:SurrogateServer`. No complete sample was found;
  Milestone 3 tries it.
- The Microsoft Store Developer CLI (`msstore`) can send a new package of
  a free product from GitHub Actions, after the first submission is made
  by hand. It needs an Entra app with a secret and the seller id.
- The program has a switch for the update check of an install already:
  `install.ini` next to the program (`update::INSTALL_FILE`). The package
  puts `update_check=no` in it, so the Store gives the updates and the
  program does not ask GitHub.
- To check in Milestone 2: where a packaged program writes its files in
  `%APPDATA%` (Windows can keep them in a private folder of the package),
  and what this does to the settings of a user who had the installer
  before.

## Milestones

1. **The account (owner).** Make the Partner Center account (Individual,
   free). Reserve the name ShokujoDX. Give Claude the values of Product
   identity: the package name, the publisher (`CN=…`) and the publisher
   display name. They are not secrets: the manifest has them. Look at
   which publisher name the Store shows to users.
2. **The package (Claude).** `packaging/windows/msix/AppxManifest.xml`:
   a full-trust desktop application; the version of `Cargo.toml` with a
   fourth number 0; the file types of the installer (`.embproj` and the
   machine files); an execution alias for `emb-cli`. The logo pictures at
   the sizes of the Store, made from `data/icon/icon.svg` by
   `tools/make-icon.py`. `install.ini` with `update_check=no`.
   `tools/package-windows.ps1 -Msix` makes `dist/<name>-windows.msix`
   with `makeappx.exe` of the Windows SDK. A test in `packaging.rs`
   checks that the manifest agrees with the program (the version, the
   file types, the names). Install the package on a test computer (a test
   certificate or developer mode) and check: the start, the settings
   folder, the file types, a file opened from Explorer, the one program
   (the inbox, ADR 0175), `emb-cli` in a terminal and `emb-cli mcp`
   with `show`.
3. **The thumbnails (Claude).** The thumbnail handler (ADR 0046) in the
   package. If it does not work, the first Store version has no
   thumbnails in Explorer, and the help says so.
4. **The first submission (owner and Claude).** The release workflow
   makes the `.msix` (no signature) with the other Windows packages.
   Claude writes the Store listing in English, German, Spanish and
   Japanese (description, features, screenshots from `docs/readme`), with
   the privacy policy (the section "Code signing policy" of the README
   has it) and the license terms (a link to `LICENSE`). The owner fills
   in the age rating, sets the price to free and sends the first
   submission by hand. The Store certifies it (hours to a few days).
5. **Later releases (Claude, optional).** The release workflow sends each
   new package with `msstore` (an Entra app; the owner makes it and adds
   its secret to GitHub). Without it, the owner uploads the `.msix` at
   each release.

With Milestone 4: ADR 0238 gets its results, the README Install section
gives the Store first for Windows, the help topics that tell how to
install say it too, and `docs/design/code-signing-steps.md` points here.

## What does not change

- The license (GPL-3.0-or-later), the repository, and how anyone builds
  the program.
- The rules of development. The package is one more package of the
  release, as the disk image of macOS and the AppImage.
- The installer and the portable zip on GitHub, and the update check in
  them.
- No new `unsafe` code and no new network code.

## Open questions

- Can the publisher display name of an individual account be another name
  than the legal name? (Milestone 1)
- The Store policies ask that a Store product gets its updates from the
  Store. The package turns the update check off; check that the Store
  accepts this in the first certification.
