# FanMover axis, fan-value, and role fixtures

These synthetic Ender-3 inputs derive from [fan-mixed-timing/control.3mf](../fan-mixed-timing/control.3mf). Each archive preserves the source ZIP entries and changes only `Metadata/project_settings.config`.

- `s-comment`: `fan_speedup_time=0.5`, layer 0 template with `M106 S255;fan on` between moves.
- `s-comment-custom`: `fan_speedup_time=0`, `fan_kickstart=1`, layer 0 template with `M106 S255;fan on` inside a custom G-code block.
- `p-comment`: `fan_speedup_time=0.5`, layer 0 template with `M106 P2;aux S255`.
- `negative-s`: `fan_speedup_time=0`, `fan_kickstart=1`, layer 0 template with `M106 S128`, a move, `M106 S-1`, then timed moves.
- `role-length`: `fan_speedup_time=0.1`, `fan_speedup_overhangs=1`, `;TYPE:Overhang wall` followed by the 10-character `;TYPE:Brim` before the fan step.
- `plus-axis`: `fan_speedup_time=0.8`, layer 0 template with `G1 X+50 Y0 F6000` between uppercase moves and a fan step. [Case matrix](../../../docs/architecture/fan-mover-axis-and-role.md#public-parity-cases)
