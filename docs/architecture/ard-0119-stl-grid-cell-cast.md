# ARD-0119: STL nearby grid cell conversion

Status: accepted (2026-12-23).

## Context

OrcaSlicer's `HashEdge::load_nearby`
(`deps_src/admesh/connect.cpp:91-97`) computes
`((a - stats.min) / tolerance).cast<int32_t>()` with Eigen. The float
quotient can be NaN (tolerance zero at the minimum coordinate, or `0/0`) or
outside the int32 range (tiny tolerance on large coordinates). C++ float-to-int
conversion outside range is undefined; x86 `cvttss2si` returns `INT_MIN`, while
the ARM rule saturates. Tolerance zero also divides every coordinate by zero.

## Decision

Ares defines one explicit conversion in
`crates/ares-core/src/stl/repair/nearby.rs::cell_component`:

- if the quotient is NaN or does not lie in
  `[-2147483648, 2147483648)`, the cell component is `i32::MIN`;
- otherwise it is truncated toward zero.

No Rust `as` cast is used for the out-of-range value; the cast only runs in the
validated range.

Consequences:

- For tolerance zero, which happens when the read-time first edge of the first
  facet has zero length (including when that facet is later removed), every
  quotient is infinite or NaN, both endpoints of every edge land in the same
  cell, `load_nearby` returns false, and the first nearby pass joins nothing.
  The second pass uses the bounding-diameter increment.
- When only some coordinates overflow, they share `i32::MIN`, fixing the result
  independent of hardware cast behaviour.

## Files where the choice matters

- Tolerance-zero witnesses: `b_degen_shortens`, `b_degen_first_gap`,
  `b_degen_open` (first facet first two corners equal or first edge zero); their
  result is undefined in Native and depends on the cast rule.
- Out-of-int32 cells with positive tolerance: `b_tiny_edge_open`,
  `b_tiny_edge_closed`, `8c1b21a5_Anycubic_Predator_buildplate_model.stl`
  (shortest edge about 1.9e-13). Ares's rule matches both Native lanes on these
  witnesses and on the 400 random control meshes.

## Files where it does not matter

- Any file whose quotients all fit int32 with positive tolerance: normal closed
  and open meshes, including the 238 already-equal real files. The guard never
  selects `i32::MIN` and the cast is exact truncation.
- Out-of-range files where every endpoint of an edge overflows together: both
  Native cast rules and Ares map both ends to the same cell, so the edge is
  skipped in that pass; only the sentinel value differs.

## Scope

The rule applies only to the nearby matching grid. Exact matching, volume
arithmetic, normals, `its_volume`, and non-STL mesh loaders are unchanged.
