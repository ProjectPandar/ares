# Lay-on-face uses each volume's cached hull like Native

## Decision

`LayOnFace.cpp:40-90` builds candidate planes from each model-part volume's
cached `get_convex_hull()` transformed by the volume matrix. The hull is the
volume's local mesh hull; the saved/assembled path copies the volume (and its
cached hull pointer) without recomputing from raw file vertices.

Ares rebuilt the hull from `raw_vertices()` plus the initial centering shift
for every ground-face operation. For saved projects with centered volumes this
reconstruction changes floating-point hull coordinates relative to the cached
hull Native uses, which can reorder candidate planes and change the selected
ground face/STL output when `--assemble` and `--ground-face-point` are
combined.

## Ares boundary

In `crates/ares-core/src/plater/lay_on_face.rs::lay_on_face_planes`, use
`volume.mesh().convex_hull_3d()` directly and transform its vertices by
`volume.transform()`, matching Native's `vol_ch = vol->get_convex_hull();
vol_ch.transform(vol->get_matrix())` merge.

## Verification

Parity tests construct a saved BBL project from `pshared.3mf` with object 3's
mesh replaced by the open cube (`cube10-open.stl`) under a unique UUID and
compare Native and Ares `--assemble --ground-face-point 5,5,5 --export-stl`
STL bytes, with the non-assembled and non-ground controls.
