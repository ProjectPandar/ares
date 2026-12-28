# Slicedata thin fills stay unsimplified

## Cause

`Print.cpp:6162-6176` serializes `LayerRegion::thin_fills` entities directly.
The original path simplification phase calls `simplify_wall_extrusion_path` and
`simplify_infill_extrusion_path` (`PrintObject.cpp:1069,1087`), which run
`LayerRegion::simplify_entity_collection` only over perimeters and fills
(`LayerRegion.cpp:1085-1133`). The `Layer.hpp:117-118` thin-fill backup never
goes through `simplify_path`/`simplify_multi_path`/`simplify_loop`.

Ares `project_slice/path_simplification.rs` also simplified
`IslandPrintEntity::Thin` via `simplify_gap_entity`, running DP/arc fitting on
exported thin fills. On `classic-narrow-island-guard/narrow-tube.3mf` native
keeps the full thin-fill polyline while Ares shortens it.

## Decision

Keep both forms on `IslandPrintEntity::Thin`: the raw generated gap entity is
used when serializing `thin_fills`, while the simplified copy is used for
the `fills` collection and G-code emission, matching `Fill.cpp:1529-1537` and
`Layer.hpp:117-118`. Exported slicedata `thin_fills` then match the original
raw geometry while emitted thin fills keep the original simplified paths.
