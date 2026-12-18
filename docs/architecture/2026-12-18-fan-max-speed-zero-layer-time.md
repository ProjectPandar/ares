# Zero `fan_max_speed` keeps layer-time fan interpolation

Date: 2026-12-18
Status: accepted for the Group A4 G8 slice (TODO 243)

## Premise

Witnesses 0513 (`--fan-max-speed 0`), 0518 (`--fan-max-speed ''`), 0519
(`--fan-max-speed 0,100`), and 0520 (`--fan-max-speed 0,100,3`) slice the `x1c`
project. In both Native lanes (official and seeded), all four produce the same
normalized G-code: layers whose adjusted layer time falls in the cooling window
emit intermediate `M106 S...` values, while the close-fan gate layer does not
emit a part-fan command. Ares emits only `M106 S0` and `M106 S255` on the same
fixtures, omitting the intermediate commands.

The `x1c-stock.3mf` fixture resolves the same relevant fan configuration:
`fan_min_speed = 100`, `fan_max_speed = 100`, `full_fan_speed_layer = 0`,
`close_fan_the_first_x_layers = 1`, `initial_layer_fan_speed = -1`,
`slow_down_layer_time = 4`, `fan_cooling_layer_time = 100`,
`reduce_fan_stop_start_freq = 1`. With `fan_max_speed = 0` and
`fan_min_speed = 100`, a layer time between 4 and 100 s produces
`int(floor(t * 100 + (1 - t) * 0) + 0.5)` (observed `S12`, `S15`, `S17`, `S28`,
`S30`, `S33`, `S35`, `S40`, `S48`, `S51`, `S68`, `S74`, ...), and a layer time
of at least 100 s keeps the `reduce_fan_stop_start_freq` baseline of 100.

### UB policy

The explicit-zero and multi-element operands are defined upstream. The wholly
empty `--fan-max-speed ''` CLI operand is also defined: the `coFloats`
deserializer takes its explicit empty-wire branch and stores one zero value
(`docs/architecture/2026-11-09-float-vector-empty-token-uninitialized-read.md`).
No Native UB result is involved; both lanes are stable and identical to the
explicit-zero row.

## Boundary

Upstream `CoolingBuffer::apply_layer_cooldown::change_extruder_set_fan`
(`CoolingBuffer.cpp:769-884`) computes the part-fan baseline for the layer:

- `fan_speed_new = reduce_fan_stop_start_freq ? fan_min_speed : 0`
  (`CoolingBuffer.cpp:769-770`);
- the first-layer override is only honoured when
  `initial_layer_fan_speed >= 0 && close_fan_the_first_x_layers <= 0`
  (`CoolingBuffer.cpp:782`, `:794-807`);
- the close-fan gate zeroes the speed for layers below
  `close_fan_the_first_x_layers` (`CoolingBuffer.cpp:864-875`);
- otherwise the layer-time branches always run (`CoolingBuffer.cpp:812-822`,
  with the comment that fan-speed interpolation according to layer time is
  always enabled):
  - `layer_time < slow_down_layer_time` sets
    `fan_speed_new = fan_max_speed` (`:813-815`);
  - `slow_down_layer_time <= layer_time < fan_cooling_layer_time` sets
    `fan_speed_new = int(floor(t * fan_min_speed + (1. - t) * fan_max_speed) + 0.5)`
    (`:816-820`);
  - `layer_time >= fan_cooling_layer_time` keeps the baseline from `:769-770`;
- the `full_fan_speed_layer` ramp (`CoolingBuffer.cpp:824-839`) then applies
  when active (here `full_fan_speed_layer = 0`, so it is inactive);
- `M106` is emitted when the resulting `fan_speed_new` differs from the
  retained `m_fan_speed`, or on the immediate-apply call
  (`CoolingBuffer.cpp:879-884`).

`GCode.cpp:10954` is the placeholder-parser registration of the
`fan_max_speed` option; the observed extra `M106` lines are the cooling-buffer
layer baseline computed above at the start of each layer, which is where the
object-stop transition marker lands.

The Ares boundary is
`crates/ares-core/src/options/part_cooling_fan.rs::PartCoolingFanRamp::speed_for_layer_time`.
Its early return `if self.max_speed == 0.0 && self.initial_layer_speed.is_none()
{ return None; }` suppresses the layer-time branches whenever `max_speed` is
zero and there is no anchored initial-layer override. Callers in
`crates/ares-core/src/project_slice/gcode_emit/cooling.rs` (`begin_layer`,
`cool_layer`, and the post-layer baseline update) and
`crates/ares-core/src/project_slice/gcode_emit/cooling/role_fans.rs` map `None`
to `0`, so Ares emits `M106 S0` where Native interpolates. The ramp is built in
`crates/ares-core/src/project_slice/gcode_emit/cooling/initialize.rs`, where
`fan_max_speed` resolves the per-filament slot with fallback to the first value
and clamps to `0..100` (an empty vector resolves to `0.0`).

## Included behavior

Remove the `max_speed == 0.0 && initial_layer_speed.is_none()` early return from
`speed_for_layer_time` and let the existing override, close-fan gate,
layer-time branches, ramp, and emission/retention logic handle zero
`max_speed` exactly as upstream does. `base_speed_for_runtime_layer_time`
already matches `CoolingBuffer.cpp:813-821`, including the `floor` + `int`
rounding order and `f32` layer-time arithmetic. Keep
`initial_layer_override`, `close_fan_first_layers`, `anchored_speed`,
`role_speed_for_layer`, and the emission/retention logic unchanged.

Cover the four witness operand shapes (`0`, `''`, `0,100`, `0,100,3`) with
whole-G-code Native comparisons on `x1c-stock.3mf` in both lanes.

## Deferred

- Adaptive volumetric speed fitting (`GCode.cpp:9569-9574`):
  `options.max_volumetric_speed` is built from raw
  `filament_max_volumetric_speed`
  (`crates/ares-core/src/project_slice/gcode_emit/motion/options/build/fields/assemble.rs:54-60`).
  `filament_adaptive_volumetric_speed` and `volumetric_speed_coefficients` are
  stored and serialized options with no runtime consumer in this slice, so a
  project that enables the fit is accepted and can diverge from Native.
  Reported as a new gap, not fixed here.
- Other fan controls (overhang, internal-bridge, ironing, support-interface,
  and additional cooling fan PWM) are unchanged.
- `fan_max_speed` values above 100, non-finite operands, and CLI rejection
  paths are outside this slice.
