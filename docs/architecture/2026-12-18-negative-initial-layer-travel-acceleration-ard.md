# Negative initial-layer travel acceleration: measured unsigned wrap

Date: 2026-12-18
Status: accepted for the Group A4 G10 slice (TODO 245)

## Boundary

On the first layer, `GCode::travel_to` reads
`initial_layer_travel_acceleration` through `get_abs_value_at` and narrows it
to an unsigned 32-bit local before its positivity gate (`GCode.cpp:10523-10527`).
A negative CLI value (`--initial-layer-travel-acceleration -1`, `-0.1%`,
`-1%`, or any negative float/percent) is therefore a negative `double` reaching
an unsigned integer conversion. Upstream's C++ conversion of a negative
`double` to `unsigned int` is undefined behavior, so this is the "Native result
from UB" policy case: Ares ports the stable measured result, not the C++
conversion mechanism.

The Ares boundary is the first-layer branch of
`crates/ares-core/src/project_slice/gcode_emit/motion/state.rs::begin_path_travel`.
The writer clamp and emission in `motion/acceleration.rs` already match
`GCodeWriter::set_acceleration_internal` (`GCodeWriter.cpp:428-473`):
`m_max_travel_acceleration` is populated only for flavors with separate travel
acceleration (`marlin2`/`repetier`/`reprapfirmware`), so `marlin` emits the
acceleration unclamped as `M204 S...`, while `marlin2` clamps it to
`machine_max_acceleration_travel` and emits `M204 T...`.

## Measured result

Across the official and seeded Native lanes, on both the `x1c` and `mk4`
saved projects, every negative value follows one rule as a measured result:

> Truncate the resolved value toward zero, then reduce modulo 2^32. Apply the
> existing `> 0` gate to the wrapped unsigned value, then `floor(value + 0.5)`
> and the writer's machine-limit clamp.

The resolved value is the CLI's absolute float, or `travel_acceleration * percent / 100`
for a percent. Both Native lanes produced byte-identical command values for
every row below; official and seeded agree.

### x1c (`gcode_flavor = marlin`, `travel_acceleration = 10000`)

`marlin` has no separate travel acceleration limit, so the wrapped value is
emitted raw in `M204 S...` on the first layer:

| Input | Resolved | Emitted first-layer command |
| --- | --- | --- |
| `-1` | `-1` | `M204 S4294967295` |
| `-0.1%` | `-10` | `M204 S4294967286` |
| `-1%` | `-100` | `M204 S4294967196` |
| `-1.5` | `-1.5` | `M204 S4294967295` (truncates to `-1`) |
| `-0.123%` | `-12.3` | `M204 S4294967284` (truncates to `-12`) |
| `-0.5` | `-0.5` | no wrapped command (truncates to `0`, fails the gate) |

### mk4 (`gcode_flavor = marlin2`, `travel_acceleration = 4000`)

`marlin2` clamps travel acceleration to `machine_max_acceleration_travel = 4000`:

| Input | Resolved | Emitted first-layer command |
| --- | --- | --- |
| `-1` | `-1` | `M204 T4000` (wrapped, then clamped) |
| `-0.1%` | `-4` | `M204 T4000` (wrapped, then clamped) |
| `-1%` | `-40` | `M204 T4000` (wrapped, then clamped) |
| `-1.5` | `-1.5` | `M204 T4000` (truncated, wrapped, then clamped) |
| `-0.123%` | `-4.92` | `M204 T4000` (truncated to `-4`, wrapped, then clamped) |
| `-0.5` | `-0.5` | first-layer `M204 T4000` omitted (truncates to `0`, fails the gate) |

The fractional cases establish truncation toward zero rather than rounding:
`-1.5` wraps as `2^32 - 1` on x1c, `-0.123%` wraps as `2^32 - 12` on x1c,
and `-0.5` truncates to zero so the gate suppresses the first-layer command
(observable on both models: mk4 omits the line-130 `M204 T4000`, x1c omits
`M204 S6000`). On the fixtures used here `-0.1%` resolves to integers
(`-10` on x1c, `-4` on mk4), so the fractional evidence is the `-1.5`,
`-0.123%` and `-0.5` rows.

## Ares change

Replace the saturating Rust `as u32` narrowing in `begin_path_travel` with the
measured rule: `trunc()`, reduce modulo `2^32`, then reuse the existing
positivity gate, `rounded_acceleration`, and writer clamp/emission. No other
acceleration option, flavor rule, or cache behavior changes.

## Deferred

- Other acceleration options (print acceleration, per-feature acceleration)
  with negative values: not measured in this slice.
- Non-finite (`NaN`, infinity) acceleration inputs: not measured in this slice.
- Unrelated first-layer travel ordering, jerk, and speed emission.
