### Flow and cooling studies mesh models OpenFOAM's edge snapping fails on (unreleased, November 2026)

- **A flow or cooling study no longer stops with "new cannot satisfy memory request"** while fitting the mesh
  to the model. OpenFOAM's Windows build ends that way on some models, a finned heatsink between two blocks
  for one, when it snaps the mesh to the model's sharp edges. Oxyde then meshes once more without that step:
  the mesh follows the faces and rounds the edges off by about a cell. `cooling_study` says so in its result
  (`mesh_note`).
