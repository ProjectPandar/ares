# Support shared entity reversal order

## Upstream boundary

`GCode.cpp:9036-9040` (`GCode::extrude_support`) chains the shared
`SupportLayer::support_fills` entity list in place with
`chain_and_reorder_extrusion_entities` when `no_sort` is false. Reversals from
that chain therefore persist in the same entity objects when a later
object/instance pass emits the shared support layer again; the second pass
chains the already-oriented entities. `ShortestPath.cpp:1490-1528` owns the
chain result and clone-based reversal for the const overload.

## Ares destination

`crates/ares-core/src/project_slice/gcode_emit/motion/support.rs` passes the
owned `layer.support_fills` list to `SharedEntityReversals::chain_support`.
`crates/ares-core/src/project_slice/gcode_emit/motion/shared_reversals.rs`
must chain that list directly. Replaying a carried flip ledger before each
chain reversed the already-mutated shared entities a second time, turning the
second object's concentric ironing rings around and shifting progress lines.

Included: direct in-place chaining of the shared support entity list and the
existing region/path emission after chaining.

Deferred: infill uses call-local copies (`GCode.cpp:8974-9008`); tree-support
no-sort emission and unrelated region config fields stay unchanged.

## Witnesses

`support-ironing-raft-offset/no-raft-concentric.3mf` and
`raft-two-layers-concentric.3mf` with `--repetitions 2 --slice 1` emit two
shared objects; the old ledger reversed the second object's inner ironing
rings and moved four M73 lines. Direct in-place chaining matches the
reference byte-for-byte after generator normalization.
