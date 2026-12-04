# FanMover lead-time fixtures

These synthetic Ender-3 inputs derive from [fan-mixed-timing/control.3mf](../fan-mixed-timing/control.3mf). Only `layer_change_gcode`, `fan_speedup_time`, and `fan_speedup_overhangs` differ from the source settings.

The templates issue timed travels and a part-fan increase at layer index 1. The `start-window` input uses a second travel that puts the float insertion argument just below 10% of the first travel. [Case matrix and duration calculation](../../../docs/architecture/fan-mover-lead-time-endpoint.md#public-parity-cases)
