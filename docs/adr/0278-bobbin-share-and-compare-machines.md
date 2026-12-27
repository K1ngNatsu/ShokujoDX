# ADR 0278: The part of the bobbin thread, and a table of machines

Date: 2026-12-26 · Status: Accepted (P28 Milestone 6).

## Decision

1. The thread use has one value for all fabrics: the bobbin thread shows
   in 40 % of each stitch on the back. Now the user can set the part
   (10 % to 80 %) that a sew-out shows, for a fabric (in the Fabric window)
   and for a machine (Hoop > Machine Settings).
2. The part of the fabric comes first, then the part of the machine, then
   40 %. The fabric is first because the user measures it on that fabric.
3. The parts are settings of the program and not values of a design or of
   the fabric list: they come from the thread and the machine of the shop.
4. The thread use, its cost, the threads to buy and the worksheet use the
   part. `emb-cli` uses 40 %.
5. **Compare Machines** (Output > Orders) shows the time of one piece and of
   the order on each machine of the user (the machines of the Machine list
   at its top, and each machine with own times). It uses the times, the
   heads and the needles of each machine, and the stitches of the design as
   they are: it does not make the plan again for each machine, because the
   difference (the longest stitch of a machine) is much smaller than the
   difference between the times.
6. The fastest machine is first. A machine with no hoop that is large
   enough is last, with a note.
7. A machine with one needle shows its color changes as thread changes by
   hand. Its times count them as color changes already.
