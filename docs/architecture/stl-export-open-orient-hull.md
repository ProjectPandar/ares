# STL orient admission for retained-open meshes

Upstream `--orient 1` runs `orientation::orient(ModelObject*)`
(`OrcaSlicer.cpp:5275-5279`, `Orient.cpp:625-636`) on the object mesh
with no closedness or volume gate: with the default `OrientParams`
(`min_volume` false, `Orient.hpp:92`) the score never reads a volume,
and a failed Qhull hull comes back as an empty mesh from the catch in
`its_convex_hull` (`TriangleMesh.cpp:1381-1384`) and scoring continues
with `bottom_hull = 0`.

Ares refuses retained-open meshes before scoring
(`geometry::load_orient_model`, arranged gate in `export_stl.rs`) and
errors when its deterministic hull returns `None`
(`auto_orient/mesh.rs:26-30`), even though the scorer itself needs no
solid volume and already computes Native-equal scores on these inputs.
This slice removes both gates, feeding the signed `its_volume` where a
solid volume field is required, and maps a missing hull to an empty
hull facet list, matching the upstream catch.

Tie cases (per `ard-auto-orientation-determinism.md`: ties verify only
Ares reproducibility, never Native byte equality; the ARD's tie-case
line is not on this base, so it is kept here): `cube10-degenerate`
five-way score tie — Ares' stable pick differs from Native's, so its
orient witness asserts reproducibility (two identical Ares runs), not
bytes. The other inputs' picks are measured identical across the
official and seeded Native binaries and keep byte witnesses:
cube10-open (0,0,-1), overhang (0,1,0) unique, sparse-runtime
(0.192450,0.192450,0.962250), bridge (0,0,1) unique, duplicate-minimal
(0,0,1) via the empty-hull path.

Deferred: nothing on the orient routes for these inputs; the raw
`--repair` exact-cleanup domain stays as admitted by the SG-B slice.
