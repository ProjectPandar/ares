# FanMover split precision, middle insertion and T flush

OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` runs FanMover
after CoolingBuffer (`src/libslic3r/GCode.cpp:5204-5209,5220-5248,5300-5305,
5316-5342`). The remaining FanMover.cpp behavior outside the lead-time
endpoint ordering is owned by three upstream sites.

## Split precision and support roles

`src/libslic3r/GCode/FanMover.hpp:33-106` stores the export precision on the
mover (`m_high_precision = writer.config.high_precision_gcode.value`), stores
`ExtrusionRole role` on every `BufferData`, and calls a split line high
precision only when `m_high_precision && !is_support(line.role)`.
`is_support` covers `erSupportMaterial`, `erSupportMaterialInterface` and
`erSupportTransition` (`src/libslic3r/ExtrusionEntity.hpp:113-118`).
`GCodeFormatter::xyz_digits(high_precision)` returns 4 or 3 and
`e_digits(high_precision)` returns 6 or 5 (`GCodeWriter.hpp:334-335`);
feedrate digits stay 3.

`src/libslic3r/GCode/FanMover.cpp:147-148,205-206` uses those digits in both
middle-insertion helpers. `_make_buffer_data` in `FanMover.cpp:444-449` stores
the start coordinate and delta; `_process_gcode_line` sets `new_data.role =
current_role` for lines pushed with `time >= 0` (`:469-472`).

## `_put_in_middle_G1` guard and copy semantics

`src/libslic3r/GCode/FanMover.cpp:135-191` inserts the pending line after the
item when `nb_sec > item.time * 0.9`, before it when `nb_sec < item.time * 0.1`,
splits only when the raw line has the `G1 ` prefix
(`raw.size() > 2 && raw[0] == 'G' && raw[1] == '1' && raw[2] == ' '`), and
otherwise inserts before the intact item. A split copies the whole
`BufferData` (`BufferData before = *item_to_split;`), scales
`before.time *= percent` and `item_to_split->time *= (1 - percent)`, updates
`before.dx/dy/dz/de` and the remaining `item` deltas, rewrites the copied
`before.raw` axes, and keeps the remaining `item` coordinates at the split
point (for absolute E, `item_to_split->e += before.de`; for relative E both
halves rewrite E). Because `before` keeps the whole record, a later split of
that half still has its start/delta/role fields.

## T handling does not flush the buffer

`src/libslic3r/GCode/FanMover.cpp:315-317` routes `T` (and lowercase `t`) to
`_process_T` (`:283-300`). That helper only updates the unused
`m_currrent_extruder`; it never sets `need_flush`. The only non-layer-end
flush is the custom-gcode fan branch (`:437-440`). A `T0` inside layer G-code
therefore stays buffered in order and does not drain earlier timed lines.

## Included

- `fan_mover.rs`/`fan_mover/helpers.rs`: add `high_precision` configuration,
  `BufferData.role`, support-role precision selection, exact
  `change_axis_value` digit selection for both helpers, `_put_in_middle_G1`
  `G1 ` guard, copied-record fields and `percent`-scaled times.
- `layers/fan_setup.rs`: pass `high_precision_gcode` into the mover.
- `fan_mover.rs`: remove the buffer flush on `T`/`t`.

## Deferred

- FanMover reader coordinate and lowercase command semantics
  (`GCodeReader.cpp:29-127`) are a separate slice.
- `_set_fan` flavor/PWM floor (`FanMover.cpp:254-260` ->
  `GCodeWriter::set_fan`) and Mach3/Machinekit `P` fan reads
  (`FanMover.cpp:101-118`) have no isolated Native CLI witness yet.
- Missing `S`/`T` words cast NaN to `int16_t` in `get_fan_speed` (UB); not
  ported.

## Public parity cases

All inputs are synthetic Ender-3 projects derived from
`tests/parity/fan-mixed-timing/control.3mf`; each archive preserves the source
ZIP entries and changes only `Metadata/project_settings.config`.

| Input | Derivation | Observed before the port |
|---|---|---|
| `split-high-precision` | `fan-mover-lead-time-endpoint/inside-window.3mf` plus `high_precision_gcode=1` | Three split `G1` lines use 3/5 digits in Ares and 4/6 in Native (`X116.000` vs `X116.0000`) |
| `g0-kickstart` | `control.3mf` with `fan_speedup_time=0`, `fan_kickstart=0.5`, layer template `G1 X100 Y100 F6000 / M106 S77 / G0 X120 Y100 F6000` at layer index 0 | Native emits `M106 S77` before the intact `G0`; Ares splits it into `G0 X115.000 Y100` and reorders `M73` |
| `t-flush` | `control.3mf` with `fan_speedup_time=0.25`, layer template `G1 X100 Y100 F6000 / G1 X110 Y100 F6000 / T0 / G1 X120 Y100 F6000 / M106 S230` at layer index 0 | Native delays `M106` ahead of the `T0` block; Ares flushes the buffer at `T0` and emits `M106` later |

Run the committed cases with the official and seeded reference lanes and
require complete ordered comparisons after the port.
