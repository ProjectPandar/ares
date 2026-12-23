# FanMover reader semantics and remaining emission fixes

OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` feeds the
FanMover pass through `GCodeReader`
(`src/libslic3r/GCodeReader.cpp:53-147`, `GCodeReader.hpp:27-30,119-129,183-196`)
and dispatches commands with `::toupper(cmd[0])`
(`src/libslic3r/GCode/FanMover.cpp:302-330`). This slice supersedes the
reader and `_set_fan` deferred notes in
`docs/architecture/fan-mover-split-flush-remainder.md`.

## Reader and command dispatch

- `parse_line_internal` takes the command word from the first non-space/tab
  to the next space, tab, `;`, CR, LF or NUL (`GCodeReader.cpp:59-67`).
  Axis words are recognized only for uppercase `X`, `Y`, `Z`, `F`, `I`, `J`,
  `E` and `P` (`:73-90`); lowercase axis letters are skipped as ordinary
  words. A value must parse with `fast_float` and end at a word boundary
  (`:91-103`).
- If a line has an E word and relative E distances are enabled, the reader's
  E position is reset to zero before the callback (`GCodeReader.cpp:110-111`).
- `update_coordinates` runs after the line callback (`GCodeReader.hpp:134-141`)
  and updates the reader position only when the command starts with uppercase
  `G` and is exactly `G0`, `G1`, `G2`, `G3` or `G92`
  (`GCodeReader.cpp:134-147`). Lowercase `g1`, `G01`, `G00`, `G28` and
  `G1foo` do not update the reader position.
- FanMover dispatches by the uppercased first command character, so lowercase
  `g`, `m` and `t` route to the G, M and T branches. G0/G1 timing tests
  `atoi(&cmd[1]) == 0 || atoi(&cmd[1]) == 1` (prefix integer parsing), and
  `line.has_f()` updates the current speed for any command word longer than
  one character when an uppercase `F` word is present
  (`FanMover.cpp:302-330`). Distances are computed from the reader's
  pre-update position (`FanMover.cpp:319-327,472-490`).

## Remaining emission fixes

- **Buffer flush threshold:** upstream uses
  `m_buffer_time_size - front.time > nb_seconds_delay - EPSILON` with
  `static constexpr double EPSILON = 1e-4` (`libslic3r.h:57`,
  `FanMover.cpp:523-543`). The whole flush loop is guarded by `time >= 0`
  (`:523`); a delayed fan line (`time == -1`) skips the flush. Ares now uses
  the double `1e-4` threshold and the `time >= 0` guard, with no separate
  `nb_seconds_delay <= f32::EPSILON` branch. No committed fixture isolates
  this threshold from other fan-mover timing; it is ported as upstream
  writes it.
- **Kickstart ending exactly at zero:** upstream acts only while
  `m_current_kickstart.time > 0` (`FanMover.cpp:402,492-498`). After a move
  consumes the remaining time exactly, the target fan command is never
  emitted. Ares now clears the kickstart at `time == 0` instead of keeping
  `Some(0)` for the next move.
- **Fan speed cast:** `get_fan_speed` casts `S` to `int16_t` first, then
  computes `100 * speed / 255.0` and truncates again
  (`FanMover.cpp:109-133,332-336`). `M106 S76.5` therefore reads as `29`,
  not `30`. Ares applies the first `int16` cast before the percentage
  conversion (and uppercases-only axis word lookup, matching
  `get_axis_value`).
- **Part cooling PWM floor:** `_set_fan` clamps non-zero speeds below
  `part_cooling_fan_min_pwm` before writing (`FanMover.cpp:254-260`,
  `GCodeWriter.cpp:1552-1558`). Ares passes the printer's
  `part_cooling_fan_min_pwm` into `set_fan_line`, so a slow-down rewrite of
  a kickstart line at 29% with floor 30 prints `M106 S76` instead of
  `M106 S74`.

## Included and deferred

- **Included:** uppercase-only FanMover axis parsing, lowercase command
  dispatch with prefix `atoi` timing, exact uppercase reader position
  updates, relative-E reset, the `1e-4` flush threshold and `time >= 0`
  guard, strict-positive kickstart expiry, `int16` S conversion, and the
  `part_cooling_fan_min_pwm` floor on FanMover-emitted fan lines.
- **Deferred:** `_process_T` extruder bookkeeping (no observable output
  effect), missing S/T cast-NaN UB in `get_fan_speed`, and
  MakerWare/Sailfish/Mach3/Machinekit `set_fan` flavor variants.
- **Adjacent dispatch fix:** `synchronizes_planner` now treats only `M1` as a
  planner synchronization (`GCodeProcessor.cpp:2857,6579-6582`); `M0` has no
  registered handler and is ignored. Verified separately with M0/M1 custom
  G-code between moves.

## Public parity cases

All committed fixtures derive from `tests/parity/fan-mixed-timing/control.3mf`
by preserving the source ZIP entries and changing only
`Metadata/project_settings.config`.

| Input | Derivation | Observed before the port |
|---|---|---|
| `g28` | `fan_speedup_time=0.1`, layer 1 template `G1 X50 Y50 F6000 / G28 X0 Y0 / G1 X100 Y100 F6000 / G1 X101 Y100 F6000 / M106 S230` | 5 differing lines; Ares moved reader position to `0,0` on `G28` |
| `lowercase-axis` | `fan_speedup_time=0.1`, layer 0 template `G1 X50 Y50 F6000 / G1 x100 y100 f6000 / G1 X120 Y100 F6000 / M106 S230` | 90 differing lines; Ares read lowercase `x/y/f` |
| `lowercase-command` | `fan_speedup_time=0.5`, layer 0 template `g1 X100 Y0 F6000 / M106 S230 / G1 X200 Y0 F6000` | 2 differing lines; Ares did not dispatch lowercase `g1`, changing `M106 S230` placement |
| `g01-command` | `fan_speedup_time=0.1`, layer 0 template `G1 X50 Y50 F6000 / G01 X100 Y100 F6000 / G1 X120 Y100 F6000 / M106 S230` | 90 differing lines; Ares updated reader position on `G01` |
| `g1foo-command` | `fan_speedup_time=0.1`, layer 0 template `G1 X50 Y50 F6000 / G1foo X100 Y100 F6000 / G1 X120 Y100 F6000 / M106 S230` | 90 differing lines; Ares failed the prefix `atoi` G1 timing test |
| `kickstart-zero` | `fan_speedup_time=0`, `fan_kickstart=1`, layer 0 template `G1 X0 Y0 F6000 / G1 X50 Y0 F6000 / M106 S128 / G1 X100 Y0 F6000 / G1 X150 Y0 F6000` | 1 differing line; Ares kept a zero-time kickstart and emitted the target `M106 S128` on the next move |
| `s-decimal` | `fan_speedup_time=0`, `fan_kickstart=1`, layer 0 template `G1 X0 Y0 F6000 / M106 S76.5 / G1 X50 Y0 F6000 / M106 S255 / G1 X100 Y0 F6000` | 4 differing lines; Ares treated `S76.5` as 30% instead of 29% |
| `fan-floor` | `fan_speedup_time=0`, `fan_kickstart=1`, `part_cooling_fan_min_pwm=30`, layer 0 template with custom-gcode `M106 S255`, then `G1 X50 Y0 F6000 / M106 S76 / G1 X100 Y0 F6000` | 2 differing lines; Ares slow-down rewrite printed `M106 S74` instead of `M106 S76` |

Run all committed cases in both the official and seeded lanes.
