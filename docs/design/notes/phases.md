# Phases, plans and audits

This file has the notes of one area of the project. The plans of the phases, the audits and the list of open work. The rules for all work and the index of all the notes are in `AGENTS.md` (ADR 0237).

## Phase plans

- Phase P2 work follows `docs/design/p2-plan.md` (seven milestones).
- Phase P3 work follows `docs/design/p3-plan.md` (eight milestones).
- Phase P4 work follows `docs/design/p4-plan.md` (seven milestones).
- Phase P5 work follows `docs/design/p5-plan.md` (seven milestones).
- Phase P6 work follows `docs/design/p6-plan.md` (eight milestones).
- Phase P7 work follows `docs/design/p7-plan.md` (six milestones).
- Phase P8 work follows `docs/design/p8-plan.md` (seven milestones).
- Phase P9 work follows `docs/design/p9-plan.md` (seven milestones; sequins, beads, chenille and Schiffli wait for a tester with such a machine).
- Phase P10 work follows `docs/design/p10-plan.md` (nine milestones; Milestone 9, the assistant, is benched by the owner).
- Phase P11 work follows `docs/design/p11-plan.md` (eight milestones; features of other programs, section 9 of the inventory); Ink/Stitch is GPL-3.0, so its algorithms can be ported with a header (rule 4); the other programs are closed source (rule 3).
- Phase P12 work follows `docs/design/p12-plan.md` (three milestones; Picture to design robust and better).
- Phase P13 work follows `docs/design/p13-plan.md` (four milestones; shop tools: quotes and run time, order details, thread stock, scripts; no customer database or invoices).
- Phase P14 work follows `docs/design/p14-plan.md` (six milestones; parametric sketch mode).
- Work after v0.2.0 (the owner's list of 2026-11-16: v0.2.1 and v0.3.0) follows `docs/design/v0.3-plan.md` (six stages).
- Phase P16 (product view) follows `docs/design/product-plan.md` (eight milestones).
- Work after P16 follows the "Review of 2026-11-18" in the roadmap (polish before new features): phase P17 (polish and lettering) follows `docs/design/p17-plan.md` (eight milestones), phase P18 (designs from other programs) follows `docs/design/p18-plan.md` (eight milestones) and has a second part, the upgrade of the 3D stitch view, in `docs/design/p18-view-plan.md` (nine milestones, started first; a picture needs no graphics card, and the engine of the view stays in `emb-render`), and phase P19 (help and tutorials) is `docs/design/p19-plan.md` (its Part 2, more tutorials, was accepted on 2026-11-24).
- Phase P20 (Japanese lettering, accepted by the owner on 2026-11-20 for v0.4.0) is `docs/design/p20-plan.md`: six milestones.
- A report of a tester comes before a milestone.
- The native formats of closed-source programs stay out of scope; the reports of testers go in the repository with no names of closed-source programs.
- Phase P21 (letter shapes, accepted by the owner on 2026-11-23) follows `docs/design/p21-plan.md`: fourteen milestones (six in the owner's order, two trials, and six later requests of the owner); its audit is "Audit of P21" in the roadmap.
- Phase P22 (checks, swatches and agents, accepted by the owner on 2026-11-25) follows `docs/design/p22-plan.md`: nine milestones from the comparison with zigzag (an open-source embroidery program under Apache-2.0; port with a header, rule 4, and describe its behavior in our own words).
- The order: travel that shows, live numbers and Quicker to Sew, test swatches (`emb_letter::swatch`), satin lean and bands of threads, machine files (check, Fix Stitches, `tools/check-writers.py`), letter measures against the eye, overlapped strokes (a trial), the open tabs come back and one program (an inbox folder in the backup session, no sockets), agents through MCP (`emb-cli mcp` on standard input and output; no network code, ADR 0109; the assistant of P10 stays benched).
- Phase P24 (the reports of 2026-12-09, accepted by the owner on 2026-12-09) follows `docs/design/p24-plan.md` (five milestones).
- Phases P25 to P36 (the documented features that are open, P25 to P33 accepted on 2026-12-26, P34 on 2026-12-28) are in `docs/design/parity-plan.md`: twelve phases, 67 milestones, and a table with the milestone of each open feature. Each phase gets its own plan file when it starts.
- Phase P27 (lettering control, accepted by the owner on 2026-12-26) follows `docs/design/p27-plan.md` (seven milestones); its audit is "Audit of P27" in the roadmap.
- Phase P28 (shop: reports, orders and library, accepted by the owner on 2026-12-26) follows `docs/design/p28-plan.md` (six milestones); its audit is "Audit of P28" in the roadmap.
- Phase P23 (lettering from shapes, accepted by the owner on 2026-12-07) follows `docs/design/p23-plan.md` (four milestones, ADR 0182): the text of a logo that is shapes with no font sews with the lettering engine.

## Audits and open work

- The roadmap sections "Audit of 2026-10-23", "Audit of P8" and "Audit of P9" list the leftovers that moved to later phases; the open exit tests are in the roadmap table of exit tests. "Audit of the whole project (2026-10-25)" lists what the owner and test users must still do, and "Audit of the whole project (2026-11-20)" has the check of code that is not needed, of the documents and of the architecture; "Audit of P11 and P12" has the leftovers and the open exit tests of those phases.
- All the open work of the project is one list, `docs/design/open-work.md`; each audit makes it current.

## Other plans

- Work on the Windows package of the Microsoft Store follows `docs/design/store-plan.md` (ADR 0238).
- Toolset direction (consumer reference product study, Sequence panel, navigation keys): `docs/design/toolsets.md`.
- Describe the behavior of closed-source embroidery products in our own words only.
