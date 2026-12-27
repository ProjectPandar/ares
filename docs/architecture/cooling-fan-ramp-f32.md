# Cooling fan ramp arithmetic is float

Upstream boundary: `CoolingBuffer::apply_layer_cooldown`'s
`change_extruder_set_fan` (`OrcaSlicer/src/libslic3r/GCode/CoolingBuffer.cpp:760-844`).

The reference computes the per-layer fan speed in float locals:
`fan_speed_new` is `float`, `fan_min_speed`/`fan_max_speed` are float copies of
the config values, and the `full_fan_speed_layer` ramp uses
`float factor = float(layer_id + 1 - close) / float(full - close)` followed by
`int(float(fan_speed_new) * factor + 0.5f)`. The final integer is then stored in
the int member `m_fan_speed`.

Ares `PartCoolingFanRamp::speed_for_layer_time` used an f64 factor and f64
multiply before `floor(+0.5)`. At the boundary `fan_max_speed = 45`,
`full_fan_speed_layer = 10`, `close_fan_the_first_x_layers = 0`, layer 7
(`layer_id + 1 = 7`, factor `7/10`), the reference float product rounds to 32
where the f64 product rounds to 31; `set_fan` emits `M106 S81` vs `M106 S79`.
The witness is `orca_cli_ender3.3mf` with `fan_max_speed = fan_min_speed = 45`,
`full_fan_speed_layer = 10`, `close_fan_the_first_x_layers = 0`,
`fan_cooling_layer_time = slow_down_layer_time = 100`.

The ramp arithmetic must use f32 (`factor`, multiply, `+ 0.5`) like the
reference; `speed_for_layer_time` returns the reference float local's value to
its caller so the separate int-state comparison can also follow the reference.
