# Inward wipe targets from original loop geometry

OrcaSlicer v2.5.0 (`40ecc66f7`) keeps the perimeter entity that supports an
inward wipe separate from the seam-shifted loop that is printed.

## Region loop boundary

- `src/libslic3r/GCode.cpp:8524-8526` copies an `ExtrusionLoop` before
  `SeamPlacer::place_seam`, so the entity in `region.perimeters` retains its
  original geometry.
- `src/libslic3r/GCode.cpp:8927-8967` constructs `WipeInwardSupport` from those
  original entities and appends each entity after it emits.
- `src/libslic3r/GCode/WipePathHelpers.cpp:22-40` computes support lines from
  `entity.as_polyline()`. For a loop, this is the original polygon, not the
  seam-split loop used for emitted motion.
- The inner support lines feed the local projection at
  `src/libslic3r/GCode/WipePathHelpers.cpp:536-564`; a seam endpoint inserted
  only by the print copy changes which candidate line is nearest.

## Rust destination

- `crates/ares-core/src/project_slice/perimeters/classic/entity_collections/types.rs`
  adds an optional pre-seam polyline to `OrderedExtrusionLoop`. Every
  constructor starts it empty.
- `crates/ares-core/src/project_slice/seam_placement/placement.rs` captures
  the loop polyline before `place_loop` and `split_at`, then stores it on the
  loop. The seam operation itself and the printed loop remain unchanged.
- `crates/ares-core/src/project_slice/perimeters/classic/entity_collections/polyline.rs`
  exposes a wipe-only accessor. It returns the captured loop for loops and
  falls back to `as_polyline()` for paths and multipaths.
- `crates/ares-core/src/project_slice/gcode_emit/motion/loop_paths/wipe_inward/support.rs`
  uses the accessor when collecting inner targets and when adding an inner
  entity before target collection is complete. Printed support lines and all
  emitted motion continue to use the split loop.

## Included behaviour

- Inner/Outer and Inner/Outer/Inner inward wipes use the original loop geometry
  to choose a local target when the seam introduces a split point.
- The change covers full and literal distances, wide outer beads, and narrow
  sandwich beads on the stock MK4 project.
- Existing ordinary wipes, disabled wipes, and no-anchor paths retain their
  current output.

## Deferred behaviour

- Printed support accumulation remains on the emitted loop. Clipping, offset
  selection, travel, retraction, seam placement, and arachne/open-path support
  are unchanged.
- Printed support geometry from the original loop is not included in this
  boundary.

## Failure modes

- A loop that never reaches seam placement has no snapshot and keeps its
  current split geometry through the fallback.
- Capturing after `place_loop` would include the inserted seam endpoint and
  leave the original-target cases mismatched.
- Applying the accessor to printed support or emitted paths would change
  already-matching output; those consumers remain on `as_polyline()`.

## Verification

Use the stock MK4 project with live OrcaSlicer and compare the complete ordered
G-code. Four option sets exercise full, literal, wide-bead, and narrow
sandwich offsets; a percentage control must remain equal. Existing inward-wipe
and retract cases must retain their results on both reference lanes.
