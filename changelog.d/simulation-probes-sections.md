### Probes, sections and the mesh view in the Simulation tab (unreleased, December 2026)

- **Model, Mesh and Results** (the panel's *Show* row, and *Model* on the command bar): the
  study's results stay while the model with its fixtures and loads, or the mesh they were
  solved on, is shown; a plot button or *Results* shows them again. *Mesh* shows the mesh
  already made while the model and the mesh settings are as they were, and makes a new one
  otherwise, without throwing the results away.
- **Section** (the panel's *Cut open*): the results, or the mesh, cut open by a plane square
  to X, Y or Z, placed anywhere across the model, *Flip* keeping the other side. The inside
  is coloured as the outside is, so the stresses or temperatures inside the part show.
- **Probes** (the panel's *Probe*): each click on the results places a probe, P1, P2…,
  labelled in the view with its value and listed in the panel with where it is; the values
  follow the plot chosen, the time of a transient study and the mode of a frequency study,
  and they read the inside on a section. *Clear* takes them away, or one at a time.
