# Cooling fan speed compares the float local with the int member

Upstream boundary: `CoolingBuffer::apply_layer_cooldown`'s
`change_extruder_set_fan` (`OrcaSlicer/src/libslic3r/GCode/CoolingBuffer.cpp:760-890`).

The reference keeps `m_fan_speed` and `m_current_fan_speed` as ints, but each
call recomputes the local `float fan_speed_new` and tests
`fan_speed_new != m_fan_speed || (immediately_apply && m_current_fan_speed !=
fan_speed_new)` before assigning `m_fan_speed = fan_speed_new` (int truncation)
and emitting `set_fan(m_fan_speed)`. With a fractional `fan_max_speed` such as
`50.4`, the float local is never equal to its truncated int member, so the
reference re-emits the base fan command at every layer start and tool change
even when the emitted integer speed is unchanged.

Ares stored only the truncated `u8` speed and compared integers, so the
repeated `M106 S127 ; enable fan` lines were suppressed. The witness is
`orca_cli_ender3.3mf` with `fan_max_speed = 50.4`, `fan_min_speed = 33.7`,
`close_fan_the_first_x_layers = 0`, `fan_cooling_layer_time = 100`,
`slow_down_layer_time = 20`.

The ramp must return the reference's float local; the cooling state must keep
the int baseline/current members and compare them against that float local
(truncating only when assigning the int members and formatting the command).
