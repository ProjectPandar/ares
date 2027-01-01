# Print-volume object state (32-bit points and bed-plane crossings)

Status: ports the shared `BuildVolume::object_state_templ`
(`BuildVolume.cpp:302-380`) path for the print-volume gate, placement scene
checks and extruder areas.

## Upstream boundary

`BuildVolume::object_state_templ` transforms each mesh vertex with
`Transform3f` (`Vec3f`), computes its side relative to
`world_min_z = float(-BuildVolume::SceneEpsilon)`, and returns `Below` only when
no vertex is on or above that limit. For a sinking volume (`may_be_below_bed =
true`) it also:

- tests vertices with `s >= 0` (`z > -SceneEpsilon`, including the exact
  `z == -SceneEpsilon` limit) through the bed callback;
- for a convex bed, projects below-bed vertices to `z = 0` and records
  `below_outside` when the projection is outside;
- unless the vertex result already settles or a convex bed is all inside with
  no below projection outside, intersects every triangle edge crossing the bed
  plane at `z = world_min_z` with the same callback, in `f32`;
- returns `Inside`, `Colliding`, `Outside` or `Below` from the accumulated
  inside/outside flags.

The bed and extruder callbacks use the same `Vec3f` points and one `Circlef`
(center/radius unscaled in `f32`, radius with `SceneEpsilon` added in scaled
coordinates), computed once per circle before the per-vertex closure. Extruder
areas use `may_be_below_bed = false` and convex `true`; their rectangle path
uses the `f32` bounding box from the `SceneEpsilon`-inflated double bounds,
while a rectangle bed's bbox path stays double.

## Core boundary

`crates/ares-core/src/project_slice/state/print_volume/object_state.rs` owns
the single `f32` implementation. All callers use it:

- `calc_volume_state` (the print-volume gate) passes the actual mesh,
  `may_be_below_bed = true`, and the bed callback; Circle/Convex are convex,
  Custom is not. Rectangle keeps its bbox path. Every bed shape returns `Below`
  when the transformed hull's maximum Z is below zero (including `Invalid`).
- `PrintVolume::volume_state` (placement scene) uses the cached convex hull for
  non-sinking volumes and the actual mesh for sinking volumes, with
  `may_be_below_bed = sinking`.
- `PrintVolume::extruder_inside` on non-rectangular beds uses the same
  hull/actual mesh choice, `may_be_below_bed = false`, `convex = true`, and the
  shared `Circlef`/`f32` rectangle callback per extruder. Rectangular beds keep
  the extruder bbox check.
- `circle_contains` is the shared `Circlef` callback; no f64 point path
  remains.

## Verification

`print_volume_object_state` tests a vertex exactly at `-SceneEpsilon` and a
sinking tetrahedron whose edge crosses the bed plane outside Circle, Convex and
Custom beds, and a circle extruder area that excludes the object. The CLI
comparison `print_volume_object_state_cli` runs both parity lanes for a round
bed with three 3MFs (edge crossing outside the circle, vertex exactly at the
limit, everything inside), comparing exit code and first message of Native and
Ares.
