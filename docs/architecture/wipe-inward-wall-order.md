# Inward wipe targets and wall order

OrcaSlicer v2.5.0 (`40ecc66f7`) separates the geometry that identifies
the material side of a wall from the geometry that supports a wipe.

## Region and loop boundaries

- `src/libslic3r/GCode.cpp:8927–8967` and
  `GCode/WipePathHelpers.cpp:22–40` build the support for each region and
  perimeter pass. Inner/Outer accumulates inner lines as walls print.
  Outer/Inner and Inner/Outer/Inner collect all inner lines in advance,
  including entities containing an inner segment among other roles.
  Keep this target set complete while adding printed lines in emission
  order. Preserve previously printed support on the deferred pass.
- `GCode.cpp:8770–8817` resolves percentage offsets and the support radius
  using the first external path's actual width. A leading overhang or a
  nominal profile width can give the wrong distance. Limit both literal
  and percentage requests to one width for Inner/Outer and half a width
  when the adjacent inner wall follows the outer wall.

In `crates/ares-core/src/project_slice/gcode_emit/motion/`, project this
wall-order distinction from the effective region into motion options.
Replace the printed-only target collection in `layer.rs` and
`loop_paths/wipe_inward/support.rs` and the unconditional first-path
width limit in `loop_paths/wipe_inward/emit.rs`. Retain the existing
perimeter ordering, clipping, local support search, path validation and
retract execution. Offset construction and other seam geometry are
outside this change.

## Public checks

Use the stock MK4 project with live OrcaSlicer and compare the complete
ordered G-code. Outer/Inner exposes an ordinary contour wipe when a later
inner wall is missing from the targets. Sandwich order exercises a literal
request and a Classic percentage request beyond half a width. Inner/Outer
at the same percentage must retain the larger offset. Keep the existing
single-wall, disabled and zero-gap controls.
