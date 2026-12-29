# Multiline infill rejoins outlines cut by clipping

## Upstream behavior

Patterns using `multiline_fill()` generate closed outlines. Clipping a closed
outline cuts it at its first point, which may lie anywhere along a line, so
the resulting pieces start and end at the same point. In v2.5.5
`FillBase::join_cut_outlines` joins ends within `SCALED_EPSILON` when
`params.multiline > 1` (`FillBase.cpp:3155-3159`) and is called immediately
after clipping by Adaptive, CrossHatch, Honeycomb, Lightning, PlanePath and
Rectilinear multiline fills (`FillAdaptive.cpp:1913`, `FillCrossHatch.cpp:223`,
`FillHoneycomb.cpp:92`, `FillLightning.cpp:45`, `FillPlanePath.cpp:149`,
`FillRectilinear.cpp:3047`).

## Ares correction

`crates/ares-core/src/fill/join_close_ends.rs` gains `join_cut_outlines`,
which calls `join_close_ends` with the scaled `1e-4` tolerance when multiline
is enabled. The shared rectilinear multiline path and each pattern clip call
it before connecting or chaining.

The anchors of internal bridges come from the same fillers
(`Layer::generate_sparse_infill_polylines_for_anchoring`, `Fill.cpp:1569-1680`),
so the lines of Lightning infill have one owner, `lightning::surface_lines` in
`project_slice/fill_entities/lightning.rs`, for printing and for anchoring.

## Witness

`tests/parity/multiline-infill-joined-outlines/witness.3mf`: honeycomb sparse
infill with `fill_multiline=2`. Official 2.5.0 leaves the clipped outline in
separate pieces (17,996 normalized moves); 2.5.5 joins them (17,960).
