# Plain `--export-3mf`: object pid and material color groups

## Boundary and upstream behavior

Upstream maps each object's `pid` through the material color groups to
an extruder id: group colors are collected into
`color_to_extruder_id_map` (`bbs_3mf.cpp:2188-2210`) and the object's
`pid` selects its extruder when volumes are generated (`:2302-2308`),
which the writer emits as the object `extruder` metadata. Ares'
loader already ports this mapping (`project/load/colors.rs`,
applied in `project/load/assemble.rs` object metadata as the region
extruder override).

Rust destination: the advanced-admission guard and the per-object
metadata in `crates/ares-core/src/project/export/geometry/load.rs`
(the plain conversion overwrites extruder metadata with the default
1 today).

## Current Ares gap

`geometry::plain` refuses any input with a non-empty color-group list
or a non-zero object `pid` (`load.rs` advanced guard), although the
loaded project already carries the mapped extruder per object.

## Contract

1. Color groups and object `pid` are admitted on the plain route.
2. Each exported object's `extruder` metadata is the loaded object's
   region extruder when the loader mapped one from its `pid`;
   otherwise it stays the current default 1.

## Included and deferred behavior

Included: two objects in two color groups (extruders 1 and 2) over
the plain route, both lanes. Deferred: per-triangle material indices
(`p1` properties select materials inside a group upstream; the Ares
model parse has no triangle material fields — separate slice if a
witness needs it).

## Verification

Public-API parity case over the generated two-group input: both
binaries with the plain `--export-3mf` argv in both lanes, whole
archive compare with the plain multi-mesh accommodations (split
member block sorted, model-settings object records unordered).
