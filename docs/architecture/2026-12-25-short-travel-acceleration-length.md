# Short-travel acceleration and jerk: length and zero values

## OrcaSlicer boundary

`src/libslic3r/GCode.cpp`, `GCode::travel_to`:

- `:10445-10447`: `travel` is the straight line from `travel_start` to the
  target. `travel_start` is `last_pos()`, or the pending start G-code
  position while exclusion volumes are active and the last position is
  undefined (`:10437-10440`).
- `:10522-10531`: on the first layer the travel takes
  `initial_layer_travel_acceleration` and `initial_layer_travel_jerk`. The
  length is not read.
- `:10533`: `is_short_travel = travel.length() <
  scale_(retraction_minimum_travel)`. `MultiPoint::length`
  (`MultiPoint.cpp:59-67`) sums the segment lengths of the scaled integer
  points. The avoid-crossing detour replaces `travel` later (`:10570-10576`),
  so the test reads the straight line.
- `:10535-10548`: with `default_acceleration > 0`, a short travel to an
  overhang wall takes `bridge_acceleration`, a short travel to an external
  wall takes `outer_wall_acceleration`, every other travel takes
  `travel_acceleration`. Each value is assigned only when it is above 0.
  There is no fall through between the three branches, so a short travel
  to a wall whose own value is 0 requests acceleration 0, which the writer
  does not emit (`GCodeWriter.cpp:440,552`).
- `:10550-10558`: with `default_jerk > 0`, a short travel to an external or
  overhang wall takes `outer_wall_jerk`, every other travel `travel_jerk`.

## Rust boundary

`gcode_emit/motion/state/travel.rs`, `begin_path_travel`, and its callers
in `gcode_emit/motion/path/start_travel` and `gcode_emit/motion/origin.rs`:

- The length was the distance from the writer position to the target in
  millimetres. After an extrusion the writer position holds the
  coordinates as printed, with three decimals, so a travel close to the
  threshold fell on the other side (1.00016 mm against 0.99987 mm
  between the unrounded points). The caller now measures from the scaled
  last position to the scaled target and compares with the scaled
  threshold.
- A short travel to a wall with acceleration 0 fell back to
  `travel_acceleration`. It now requests 0, as upstream does.

## Included and deferred

Included: the length of the short-travel test and the zero value of
`bridge_acceleration` and `outer_wall_acceleration`.
Deferred: nothing adjacent is changed; the first-layer branch and the jerk
values already match.

Verification: `sweep_parity/large_models/short_travel_acceleration.rs`
compares the complete output for `extruder_idler.obj` on a Klipper
printer: a minimum travel of 0.6391 mm and of 0.9173 mm (travels to an
external and to an overhang wall whose two lengths lie on both sides, the
second with first-layer travel values of their own), and
`outer_wall_acceleration=0` and `bridge_acceleration=0`.
