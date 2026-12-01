### The MCP server holds assistants to usable models (unreleased, December 2026)

- **`review`** says what a careful CAD user would point out before handing a model on. In a
  part: a failed feature, no solid, a part off the origin, a first sketch off the standard
  planes, a sketch that can still move, imported geometry, several solids in one part. In an
  assembly: nothing fixed, a component held by no mate, a mate that cannot be met, parts inside
  one another, a second fixed component, what can still move.
- **`save_part` and `save_assembly` refuse to save past an error** of the review, unless the
  assistant accepts it with a reason (`accept`), and report the warnings with every save;
  `part_info` and `assembly_info` show the findings too.
- **The server's instructions and tool descriptions say the rules up front**: parts centred on
  the origin with fully defined sketches on the standard planes, assemblies with the base part
  fixed and every other part placed by mates.
