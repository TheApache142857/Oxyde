### Forms: freeform bodies from a control cage (unreleased, December 2026)

- **Form**, as Fusion 360's: a body whose smooth surface follows a cage of four-sided faces.
  Its surface is a Catmull–Clark surface made of real CAD faces (bicubic patches), so a form is
  a solid like any other: it is measured, cut by Section View, exported to STEP.
- **The MCP server makes and shapes forms**: `form_create` starts one from a box, a quadball, a
  cylinder or a torus, `form_cage` lists its points and faces, and `form_edit` moves, scales and
  turns points, faces and edges (picked by id or by where they are) and refines the cage, which
  adds control without changing the shape.
- Forms show in the timeline. Shaping them in the window comes next.
- Parts holding a form are saved as `format_version` 5: older Oxyde builds refuse them with a
  message.
