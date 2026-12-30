# Support extrusion chaining uses call-local reversed clones

## Upstream boundary

`GCode::extrude_support` (`GCode.cpp:9060-9143`) takes
`const ExtrusionEntityCollection &support_fills`. It collects
`std::vector<const ExtrusionEntity *>` in stored order for the requested role
(`:9094-9101`) and, when `!support_fills.no_sort`, calls the const overload
`chain_and_reorder_extrusion_entities(extrusions, m_last_pos.to_point(),
reversed)` (`:9107-9108`). `ShortestPath.cpp:1513-1528` performs chaining
with call-local `reversed_clones`: a reversed entity is a clone appended to
`reversed`, while the original `support_fills` collection and its entity
orientations are never modified. Every later call, for another instance that
shares the same support layer or for the subsequent ironing call, starts from
the stored order and stored orientations.

## Ares destination

`crates/ares-core/src/project_slice/gcode_emit/motion/support.rs` now takes
`&[SupportExtrusionEntity]` and filters the two emission groups (ordinary and
ironing) into borrowed references in stored order. Each group is chained with
`chain_and_reorder_entities_const`
(`perimeters/classic/shortest_path/entity_chain.rs`), cloning only entities
whose direction is reversed; nothing is written back to
`layer.support_fills`. The old shared-reversal ledger
(`motion/shared_reversals.rs`, `SharedEntityReversals`, `ReversalScope`,
`SharedLayerId`, `shared_reversals`, `shared_toolpath_object`,
`print_sharing`) and the `EmissionPhase` wrapper were removed; emission
receives `LayerGeometry` directly, and support layers are read-only during
emission.

Included: role filtering and const chaining for the ordinary and ironing
support groups, plus the support-layer borrow narrowing in
`support_entry.rs`, `tool_entry.rs` and `tool_entry/sublayer.rs`.

Deferred: infill already uses the same call-local const chaining
(`motion/layer.rs:260-275`); tree-support no-sort structure and unrelated
motion state are unchanged.

## Witnesses

Three build instances of one object in
`support-ironing-raft-offset/three-instances-concentric.3mf` share one
support layer with concentric support ironing. On the old in-place code
(`a33f964204`), the second instance inherited the first instance's reversed
directions and the two generated G-codes differed at line 713
(`M73 P2 R90` vs `G1 X104.59 Y104.83 E.01044`). The ordinary grid control
`three-instances-grid.3mf` (normal grid support, ironing disabled) already
matched on `a33f964204` and remains a byte-for-byte control. Both are sliced
with `--slice 1` and compared with the 2.5.5 reference after generator
normalization. The earlier `--repetitions 2` concentric fixtures remain
covered on both raft and no-raft projects.
