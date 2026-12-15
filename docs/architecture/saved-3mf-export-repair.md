# Repair volumes before exporting a saved 3MF

In OrcaSlicer 2.5.0, the transform loop runs before export actions
(`OrcaSlicer.cpp:4909,5246–5259,6297`). When `--repair` is enabled,
OrcaSlicer visits every volume of every loaded object. A successful
change replaces the mesh and restores its painting
(`Model.cpp:3029–3046`). Orientation and arrangement then see the
updated geometry (`OrcaSlicer.cpp:5270–5285,5619`).

For an unsliced saved project, `--export-3mf` writes that transformed
model (`OrcaSlicer.cpp:6423–6425,8081,8377–8405`). Apply the existing
volume repair operation to the composed project before orientation.
Omitting repair preserves the loaded mesh. This change uses the same
supported repair operations as the saved slice route.

## Verification

Have the Native CLI save a cube with one triangle duplicated. Number
its vertices in order of first use so removing the duplicate leaves the
vertex table unchanged. Export this saved input with both executables,
with and without repair. Compare the ordered vertices and triangle
indices of the resulting meshes. Without repair, all thirteen triangles
remain. Repair removes the extra copy (`MeshRepair.cpp:368–419`).
