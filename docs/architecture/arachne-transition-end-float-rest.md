# Arachne transition-end rest precision

## Upstream boundary

- `OrcaSlicer/src/libslic3r/Arachne/SkeletalTrapezoidation.cpp:1105-1170`,
  `SkeletalTrapezoidation::generateTransitionEnd`.
- The function computes the recursive transition rest as a `float` (`float rest =
  end_rest - (start_rest - end_rest) * ... / ...` at `:1129`) while its parameters
  are `double`. The recursive call at `:1158` passes that rounded float widened to
  `double`, and `:1165` stores it in `Node::transition_ratio` (a `float`).
- `SkeletalTrapezoidation.cpp:1499` and `:1734` consume `transition_ratio` and the
  interpolated beading widths; `VariableWidth.cpp:78` turns the resulting
  `coord_t` widths into extrusion widths (`;WIDTH`), and `GCode.cpp:9863-9865`
  emits the width tag. Feed-rate tags follow from the same `Flow::mm3_per_mm`.

## Rust boundary

- Destination: `crates/ares-core/src/arachne/trapezoidation/transitions/ends.rs`,
  `SkeletalTrapezoidation::continue_transition_end`.
- Included: rounding the recursive rest to `f32` before the next edge and storing
  that rounded value in `transition_ratio`.
- Deferred: none of the surrounding Arachne graph/transition behavior; the
  existing Arachne scaffold is the compatibility shell and is unchanged apart from
  this precision boundary.

## Effect

Transition-zone bead widths no longer differ by one scaled unit (`0.000001 mm`)
from Native; the same one-unit difference had also changed the volumetric
feed-rate cap printed on the following `G1 F` lines.
