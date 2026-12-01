### Export to SolidCraft (unreleased, December 2026)

- **File › Export › SolidCraft design** writes a `.sc` file that SolidCraft opens as a design of
  its own: the exact solids, with their colours, as an Import feature of its timeline, so it
  reopens without the STEP file. The part's or the assembly's visible parts, placed. The
  command line writes one too: `oxyde-cli export part.oxyprt --out part.sc`.
- **Parts built with the solidcore kernel export to STEP**, through solidcore's own writer,
  with their colours (not yet their material): File › Export › STEP and the SolidCraft design
  work with that kernel too.
