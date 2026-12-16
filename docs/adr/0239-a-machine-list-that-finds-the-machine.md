# ADR 0239: A Machine list that finds the machine

Date: 2026-12-16 · Status: Accepted (the owner, 2026-12-16: "build the
machine list upgrades", the proposal of the session of ADR 0236). Adds
to ADR 0095 and 0099.

## Context

The machine library has 122 machines since ADR 0236. The Machine list
(Design > Machine and Hoop) showed all of them in one list, and the
first start had the same long list. Users asked for more machines, so
the list will get longer. The owner asked if a machine wizard with many
pages (as some slicer programs of 3D printers have) is better. A printer
has hundreds of settings; an embroidery machine has about six, and its
model sets almost all of them. So the program does not get a wizard; the
lists get the help to find a machine.

## Decision

- The Machine list (`machine_list::list`) has a **Search** field at its
  top. A search finds the machines whose brand and name have each word
  of the text (no difference of capital letters, spaces and hyphens:
  "pe 800" finds the PE800).
- With no search text, the list shows **Your machines** first: the
  Generic machine, the machine of the first start (`Settings::machine`),
  the machine of the design, the machines that the user picked last
  (`Settings::recent_machines`, at most `machine_list::RECENT`) and the
  user's own machines. Under **All machines**, each brand has a section
  with its models (the machines with no brand are "Generic and other
  machines"); the section of the machine of the design is open.
- The tooltip of each machine, and of the closed list, gives its file
  formats (the format for new files first), its largest flat hoop and
  its needles (`machine_list::details`), so the user can compare them
  with the manual.
- The first start asks for the **Brand**, then the **Model** of the
  brand, and shows the same details under them.
- My Machines has **Copy a Library Machine…**: the form of a new machine
  starts with the values of a library machine (`copy_for_user`: the
  name with "(mine)", no id, only the formats that the program writes).
- The list keeps its search text while it is open (in the memory of
  egui, by list), and a closed list starts with no text.

## Consequences

- A tutorial step that chooses a machine (`choose = ["Machine", …]`)
  types its name in the search field of the list, as for the font
  lists; the tutorials did not change.
- A new place that changes the machine of the user calls
  `machine_list::remember`, so the machine shows in Your machines.
- The help topic "Machines and hoops" tells how to find a machine, in
  the four languages.
