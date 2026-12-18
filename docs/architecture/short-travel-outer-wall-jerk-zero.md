# Short-travel outer wall jerk when `outer_wall_jerk` is zero

## Upstream behavior

`GCode::travel_to` (`GCode.cpp:10517-10556`) selects the travel jerk for a
move that is not on the first layer:

- with `default_jerk <= 0`, the jerk stays 0;
- when the travel is shorter than `retraction_minimum_travel` and the
  destination path is `erExternalPerimeter` or `erOverhangPerimeter`, the jerk
  is `outer_wall_jerk` only if `outer_wall_jerk > 0`; otherwise it stays 0 and
  does not fall back to `travel_jerk`;
- every other travel uses `travel_jerk` when that value is positive.

`GCodeWriter::set_jerk_xy` (`GCodeWriter.cpp:483-489`) emits nothing when the
requested jerk is below 0.01, so a zero short-travel outer-wall jerk leaves the
writer's current jerk untouched. The later extrusion-path emission
(`GCode.cpp:9452-9471`) then sets the per-path jerk (`outer_wall_jerk` when
positive, otherwise `default_jerk`) at the path's print-acceleration block.
That is why a zero `outer_wall_jerk` produces the outer wall `M205` after the
path's `M204 P...`, not on the approach travel.

`--outer-wall-jerk ''` is the empty `Floats` operand: the configuration
deserializer (`Config.hpp:932-946`) stores one zero element, so it resolves to
the same zero setting as `--outer-wall-jerk 0` on the saved-project slice
route.

## Ares boundary

`project_slice/gcode_emit/motion/state.rs::begin_path_travel` (`:354-363`)
folds the `outer_wall_jerk > 0.0` test into the short-travel condition:

```rust
} else if travel_distance < state.options.short_travel_distance
    && matches!(destination_feature, "Outer wall" | "Overhang wall")
    && state.options.outer_wall_jerk > 0.0
{
    state.options.outer_wall_jerk
} else {
    state.options.travel_jerk
};
```

With `outer_wall_jerk = 0` the short-travel outer/overhang case falls through
to `travel_jerk`, so `set_accel_and_jerk` emits an early `M205 X9 Y9` on the
approach travel. The writer's cached jerk is then already correct at the path
start (`motion/path.rs:245`), moving the `M205` one emission earlier than
Native on each short outer-wall travel.

## Change

Select the short-travel destination role before testing `outer_wall_jerk`:
when a non-first-layer travel is short and targets the outer or overhang
perimeter, return `outer_wall_jerk` if it is positive, otherwise zero (no
`travel_jerk` fallback), matching `GCode.cpp:10517-10556`. Long travels and
other destination roles keep `travel_jerk`. The first-layer jerk branch is
unchanged.

## Verification

Whole-G-code parity with Native on the saved `adaptive-cubic-bodies/mk4-stock`
project for both `--outer-wall-jerk 0` and `--outer-wall-jerk ''`, in both
parity lanes; the `M205 X9 Y9` lines in the witnesses must move from the
approach travel to the outer-wall extrusion block, and the existing M205
machine-limit cases must keep matching.
