# By-object per-object skirt refusal condition

## Upstream boundary

`Print::has_skirt()` (`Print.cpp:844-850`) is `skirt_height > 0` (and not a
belt printer); it does not inspect `skirt_loops`. `Print::has_infinite_skirt()`
(`Print.cpp:839-842`) is `draft_shield == enabled && skirt_loops > 0`.
`_make_skirt` computes `generate_skirt = has_skirt() || has_infinite_skirt()`
(`Print.cpp:4036`) and sets the shared-group flag while walking the
skirt/brim groups whenever `generate_skirt && skirt_type == PerObject &&
group.instances.size() > 1` (`Print.cpp:4416-4428`). The refusal in
`Print::make_skirt_and_brim` (`Print.cpp:3895-3904`) therefore triggers when
the groups are built (`has_skirt() || has_infinite_skirt() || has_brim()`),
the sketch is per-object, the sequence is by object, and a shared group was
marked; `skirt_loops` only decides whether any loop extrusion is emitted, not
whether the refusal is evaluated. `Print.cpp:844-850` also keeps belt
printers out.

## Ares boundary

`project_slice/gcode_emit/skirt/generate.rs` already computes `infinite_skirt`
and `generate_skirt` with the same predicates (`Print.cpp:839-850,4036`). The
refusal guard now uses `generate_skirt` directly instead of requiring
`loops_count > 0`, and returns `SliceError::Slicing` through
`slicing_error(traversal, ...)` so the CLI emits the original exit code,
`result.json` fields, and stderr text rather than the generic invalid-input
exit.

Neighbour cases keep their original outcomes: `skirt_height == 0` with
draft-shield disabled does not generate a skirt, `draft_shield == enabled`
with positive loops does, a combined skirt is not a per-object group, and
brim-only layers without a generated skirt skip the refusal.
