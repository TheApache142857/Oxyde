### Thermal studies through the MCP server (unreleased, November 2026)

- **`thermal_study`**, a new tool of `oxyde-mcp`: a steady-state thermal study of the open assembly or
  part, run with the Simulation tab's engine. Loads are the tab's (temperature, heat power, heat flux,
  convection, radiation, internal heat) on faces picked by selectors; the faces of different bodies found
  touching are bonded, as *Run* bonds them.
- **It answers in numbers**: each body's lowest, mean and highest temperature, the hottest and coldest
  points, the heat every load puts in or takes out with the balance, the temperature at probe points and
  over report faces, and on request a picture of the colour bands.
- **`"save": true` writes the study into the model's `.oxysim`**, added or in place of the study of the
  same name, so it is there in the Simulation tab when the model is opened, ready to run again.
- A mesh over 600 000 nodes is refused with the element size that would fit.
- **`cooling_study`**, a second new tool: the Simulation tab's Cooling study of the open assembly or
  part, run through OpenFOAM. Air (or another fluid) flows round the model at a given velocity, or rises
  from it under gravity, while the bodies conduct their heat to it. It reports each body's temperatures,
  the heat the fluid takes against the heat put in, and for each set of faces asked for the heat they
  give the fluid and the film coefficient that amounts to, the number a thermal study's convection takes.
- **A run can be sized first**: `"only": "mesh"` meshes the case and reports its cells, `"only": "case"`
  only writes it. The case folder is kept and opens in ParaView; `"save": true` writes the study into the
  model's `.oxysim` as a cooling study.
