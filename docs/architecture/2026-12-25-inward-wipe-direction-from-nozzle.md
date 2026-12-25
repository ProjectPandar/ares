# Inward wipe: the direction of a candidate is taken from the nozzle

## OrcaSlicer boundary

`src/libslic3r/GCode/WipePathHelpers.cpp`,
`offset_wipe_path_toward_support` (`:692-917`), called from
`GCode.cpp:8809`:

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

`gcode_emit/motion/loop_paths/wipe_inward/validate.rs`,
`Validator::candidate`: the direction test was given the candidate's own
start (the loop start for the offset and translated candidates, the
extrusion end for the reversed ones) and only the direct candidate used
the nozzle position (`select.rs`). It now uses `params.wipe_start` for all
candidates, and `CandidateGeometry` has no separate start for the direction
test.

## Included and deferred

Included: the start point of the direction test across all inward wipe
candidates.
Deferred: `lines_near_seam` (`:703-722`), which only limits the walls that
are searched to the area a wipe can reach.

## Verification

`sweep_parity::large_models::inward_wipe_direction`: `frog_legs.obj` on the
Ender-3 V2 with `wipe_inward = 1` under both `classic` and `arachne` wall
generation, comparing complete output against Native.
