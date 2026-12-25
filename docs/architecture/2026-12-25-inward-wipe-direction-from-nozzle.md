# Inward wipe: the direction of a candidate is taken from the nozzle

## OrcaSlicer boundary

`src/libslic3r/GCode/WipePathHelpers.cpp`,
`offset_wipe_path_toward_support` (`:692-917`), called from
`GCode.cpp:8809`:

- `:703-726`, `lines_near_seam`: both `target_perimeter_lines` and
  `printed_perimeter_lines` (`:755-757`) are filtered to segments whose
  bounding box overlaps `BoundingBox{seam_start, seam_end, wipe_start}`
  offset by `max_wipe_length + 2 * miter_limit * max_support_distance`
  before building the AABB distance trees. Because `support_offset_at_start`
  (`:507-518`) projects the sampled offset perpendicular to the single
  nearest segment returned by `AABBTreeLines::LinesDistancer`, filtering
  to the seam area also determines tie-breaking at shared inner-wall corners.
- `:20-37`, `WipeInwardSupport::append` (called from `GCode.cpp` on the
  original unsplit `ExtrusionEntity`, while `extrude_loop` works on a
  local copy at `GCode.cpp:8526`): both `printed_lines` and `inner_lines`
  take the pre-seam polyline of each entity.
- `:771-799`, `validate_candidate`: every candidate, whichever way it was
  built, is checked with
  `wipe_path_stays_on_material_side(path, wipe_start, ...)` (`:785-788`).
  The second argument is the nozzle position `wipe_start`; the lambda's own
  `path_start` is used only for `initial_connector_is_clear` (`:789-790`).
- `:614-627`, `wipe_path_stays_on_material_side`: the first test is the
  direction of the first move, `path.points[1] - path_start`. The
  candidate is refused when that move is shorter than `SCALED_EPSILON` or
  when its cosine with the support direction is below
  `min_support_alignment` (0.5, `:53`).
- `:801-808`, `:815-831`, `:836-855`, `:858-887`: the offset, translated,
  direct and reversed candidates all go through `validate_candidate`.

With a seam gap the nozzle stands at the end of the extrusion, not at the
start of the loop. The first point of an offset candidate lies beside the
loop start, so seen from the nozzle the first move leans back by the
length of the gap. Where the inner wall is not straight below the seam,
that is enough to bring the cosine under 0.5: Native refuses the forward
candidate and takes the reversed one (`:907-912`).

## Rust boundary

- `gcode_emit/motion/loop_paths/wipe_inward/validate.rs`,
  `Validator::candidate`: the direction test was given the candidate's own
  start (the loop start for the offset and translated candidates, the
  extrusion end for the reversed ones) and only the direct candidate used
  the nozzle position (`select.rs`). It now uses `params.wipe_start` for all
  candidates, and `CandidateGeometry` has no separate start for the direction
  test.
- `gcode_emit/motion/loop_paths/wipe_inward/mod.rs`, `apply`: filters
  `support.inner_lines` and `support.printed_lines` to the seam area
  (`lines_near_seam`) before building the AABB trees.
- `gcode_emit/motion/loop_paths/wipe_inward/support.rs`,
  `WipeInwardSupport::append`: builds `printed_lines` from
  `entity.wipe_polyline()` (the pre-seam polyline), matching `inner_lines`
  and upstream `WipeInwardSupport::append`.

## Included and deferred

Included: the start point of the direction test across all inward wipe
candidates, seam-area filtering of target and printed support lines, and
pre-seam printed support lines.
Deferred: nothing of `offset_wipe_path_toward_support` (`:692-917`).

## Verification

`sweep_parity::large_models::inward_wipe_direction`: `frog_legs.obj` on the
Ender-3 V2 with `wipe_inward = 1` under both `classic` and `arachne` wall
generation, plus `calicat.drc` under `classic` wall generation for seam-area
support filtering, comparing complete output against Native.
