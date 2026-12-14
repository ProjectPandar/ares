# Signed its_volume for retained-open STL unit conversion

Upstream decides `--convert-unit` from `get_object_stl_stats().volume`
(`Model.cpp:978-1041`, thresholds at `:976` and `:1016`), which is the
signed `its_volume` of the repaired mesh (`TriangleMesh.cpp:61-64` via
`fill_initial_stats` at `:223-224`; `TriangleMesh.cpp:1479-1495`) scaled by
`|det|` of the volume/instance matrix (`Model.cpp:2641-2642`) — 1 for a
fresh STL load. The value exists for open meshes exactly as for closed
ones: retained open facets still enter the indexed set and its stats.

Ares' `geometry::solid_volumes` instead returns the closed-shell repair
volume (`stl::load`, `repair.rs:40-55`) and refuses retained-open meshes
by name when it is `None`. The signed `its_volume` over the repaired
triangles is already ported (`geometry.rs:251`, used for plain 3MF) and
matches upstream digit-for-digit on the six retained-open census inputs
(1000.000061035, 833.333374023, 2416.666992188, 0, 2688, 0).

This slice feeds that signed value (no `abs`: upstream compares the
signed volume against the thresholds, meters first at
`OrcaSlicer.cpp:4961-4972`) when the closed-shell volume is absent.
Closed remainders keep their existing volume source. Witnesses: the six
retained-open inputs on the convert routes (singular/plural, arranged
and `--arrange 0`) against live Native in both lanes; sparse-runtime
and duplicate-minimal scale by 1000 (meters), the other four are
unchanged. Arranged placement of the scaled duplicate-minimal relies
on the stacked wide edge-compare slice.
