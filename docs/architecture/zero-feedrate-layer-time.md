# Zero-feedrate moves in layer-time cooling and FanMover

## Upstream behavior

`CoolingBuffer::parse_layer_gcode` parses `G0`/`G1`/`G2`/`G3` movements with a
single float position vector (`CoolingBuffer.cpp:402-516`). `F0` sets `new_pos[4]` to zero. When a movement
has a non-zero length but the current feedrate is zero, `line.time` is
`length / 0`, i.e. positive infinity; the subsequent layer slowdown keeps
that non-finite contribution in `layer_time`.

`CoolingBuffer::apply_layer_cooldown` then evaluates the fan branches with
float comparisons against `slow_down_layer_time` and
`fan_cooling_layer_time` (`CoolingBuffer.cpp:808-823`). For a non-finite
`layer_time` both comparisons are false, so the base fan speed remains the
existing `fan_min_speed` (when `reduce_fan_stop_start_freq` is enabled) or
zero, and no layer-time interpolation or `fan_max_speed` short-layer branch
is taken.

`FanMover::_process_gcode_line` adopts a line's `F` word and computes the
move duration as `dist / m_current_speed` (`FanMover.cpp:270-430`). An `F0`
line therefore leaves `m_current_speed` at zero; a following move without a
new `F` word produces `dist / 0` = infinity. The infinity participates in
buffer time accumulation, flush comparisons and delayed fan insertion exactly
as the original float computation does. The Rust port must not replace zero
or negative feedrate division with a zero duration: that changes which moves
carry a delayed fan command and when `M73` lines flush.

## Ares correction

The layer-time fan path must use the runtime `layer_time` whenever it is
present, including non-finite values, instead of falling back to the static
per-layer ramp for infinite/NaN layer times. The FanMover motion-time path
must evaluate `dist / current_speed` without a positive-speed guard so zero
speed yields the same infinity/NaN behavior as the original.

## Witnesses

- `tests/parity/shared-mesh-centering/minus-one-fresh.3mf` with
  `retraction_speed=["0"]`, `fan_max_speed=["50"]`: layer-change fan command
  differs before the correction.
- `tests/parity/fan-mover-axis-role/s-comment-custom.3mf` with
  `retraction_speed=["0"]`: FanMover delayed-fan placement and layer fan
  speed differ before the correction.
