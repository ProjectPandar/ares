# FanMover reader and remainder fixtures

These synthetic Ender-3 inputs derive from [fan-mixed-timing/control.3mf](../fan-mixed-timing/control.3mf). Each archive preserves the source ZIP entries and changes only `Metadata/project_settings.config`.

- `g28` sets `fan_speedup_time=0.1` and a layer 1 template with a homing `G28 X0 Y0` between timed moves and a fan step.
- `lowercase-axis` sets `fan_speedup_time=0.1` and a layer 0 template with a lowercase-axis `G1 x100 y100 f6000` move between uppercase moves and a fan step.
- `lowercase-command` sets `fan_speedup_time=0.5` and a layer 0 template with `g1 X100 Y0 F6000`, `M106 S230`, `G1 X200 Y0 F6000`.
- `g01-command` sets `fan_speedup_time=0.1` and uses `G01 X100 Y100 F6000` between uppercase moves.
- `g1foo-command` sets `fan_speedup_time=0.1` and uses `G1foo X100 Y100 F6000` between uppercase moves.
- `kickstart-zero` sets `fan_speedup_time=0`, `fan_kickstart=1` and a layer 0 template whose `M106 S128` kickstart is consumed exactly by a 50 mm move at 100 mm/s.
- `s-decimal` sets `fan_speedup_time=0`, `fan_kickstart=1` and uses `M106 S76.5` before a 50 mm move.
- `fan-floor` sets `fan_speedup_time=0`, `fan_kickstart=1`, `part_cooling_fan_min_pwm=30`, and a custom-gcode `M106 S255` followed by `M106 S76` before a move. [Case matrix](../../../docs/architecture/fan-mover-reader.md#public-parity-cases)
