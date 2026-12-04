# FanMover custom-region fixtures

These synthetic Ender-3 projects derive from the geometry and saved settings in [fan-mixed-timing/control.3mf](../fan-mixed-timing/control.3mf). Each archive preserves the source ZIP entries and changes only `Metadata/project_settings.config`. The setting deltas are limited to `fan_speedup_time`, `fan_kickstart` and `layer_change_gcode`.

The nonempty templates emit an ordinary 60% part-fan command, a 20% command inside the selected comments, and an ordinary 40% part-fan command at layer index 1. The auxiliary control addresses P2 for the 20% command. The empty controls use the original empty template. [Case matrix](../../../docs/architecture/fan-mover-custom-fan-state.md#public-parity-cases)
