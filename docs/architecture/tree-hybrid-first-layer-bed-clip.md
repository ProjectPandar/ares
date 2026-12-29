# Tree Hybrid expanded first layer stays on the bed

## Upstream behavior

Tree Hybrid expands the first support layer base areas by
`raft_first_layer_expansion` after the support was clipped to the machine
border (`TreeSupport.cpp:2575-2592` in v2.5.5). The expanded areas are
therefore intersected with `m_machine_border` before being stored, so support
lines cannot be emitted beyond the printable bed.

## Ares correction

`crates/ares-core/src/project_slice/support_material/tree/non_organic/drawing/hybrid_expansion.rs`
intersects its expanded base areas with the drawing bed polygon; the drawing
layer passes `self.bed` into `HybridExpansion`.

## Witness

`tests/parity/tree-hybrid-bed-expansion/witness.3mf`: an 8 mm block with a
ledge 2 mm from the right edge of a 56 mm wide bed, Tree Hybrid with a 5 mm
first-layer expansion. Official 2.5.0 emits support at X=59.1 and fails
(exit 154); 2.5.5 keeps support within X=56.
