# FanMover split/flush remainder fixtures

These synthetic Ender-3 inputs derive from [fan-mixed-timing/control.3mf](../fan-mixed-timing/control.3mf). Each archive preserves the source ZIP entries and changes only `Metadata/project_settings.config`.

`split-high-precision` derives from [fan-mover-lead-time-endpoint/inside-window.3mf](../fan-mover-lead-time-endpoint/inside-window.3mf) and adds `high_precision_gcode=1`. `g0-kickstart` sets `fan_speedup_time=0`, `fan_kickstart=0.5`, and a layer template with a timed `G1`, a 30% fan increase, and a timed `G0` at layer index 0. `t-flush` sets `fan_speedup_time=0.25`, `fan_kickstart=0`, and a layer template with two timed `G1` travels, `T0`, a third travel, and a 90% fan increase at layer index 0. [Case matrix](../../../docs/architecture/fan-mover-split-flush-remainder.md#public-parity-cases)
