# Fast purge temperature

OrcaSlicer v2.5.0 `PrintConfig.cpp:3155–3176` defines nullable ordinary and
Fast purge nozzle temperatures. `GCode.cpp:1426–1445,10971–10986,11306–11324`
selects the per-filament Fast value when `prime_volume_mode` is `Fast`. In each
mode, a zero setpoint falls back to the upper recommended nozzle temperature.
The resulting `flush_temperatures` vector addresses logical filament slots.

Project filament variant projection in `options/project_variants/filament.rs`
selects the effective field. The shared `gcode_emit/placeholders.rs` vector
then serves the machine and filament-change templates, including Type1 tower
changes. This slice covers that temperature selection. Tower timing and preheat
injection belong to the G-code processor.

A two-color X1 Carbon project exercises the option on a towerless Fast purge.
Compare the complete Native, public API and CLI streams with the setpoint at
zero and at 245 °C. Verify the resolved setpoint on the emitted `M620.1` command.
