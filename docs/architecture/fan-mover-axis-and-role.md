# FanMover axis values, negative fan speed, and TYPE tag length

OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` parses
FanMover fan values with `get_axis_value` (`src/libslic3r/GCode/FanMover.cpp:72-94`),
checks the raw fan value before converting it (`FanMover.cpp:109-133,332-336`),
gates role changes on the raw comment length (`FanMover.cpp:448-451`), and
parses motion axis words through `GCodeReader`/`fast_float`
(`src/libslic3r/GCodeReader.cpp:75-103`).

## Upstream boundary

- `get_axis_value` searches the whole raw line for the first space-plus-letter
  pair (`" S"`, `" P"`, `" T"`), then reads a numeric prefix with `strtod`.
  The first matching position wins, a tab before the letter does not match,
  and a non-numeric tail after the letter yields `0` because the `pend != c`
  check compares with the start of the line. Thus `M106 S255;fan on` and
  `M106 P2;aux S255` still parse the numeric prefix (`FanMover.cpp:72-94`).
- `get_fan_speed` returns the raw `int16_t` value. `_process_gcode_line`
  tests `fan_speed >= 0` before computing `100 * fan_speed / 255.0`, so a
  negative `S` value (for example `M106 S-1`) is not treated as a fan command
  (`FanMover.cpp:109-133,332-336`).
- A `;TYPE:` comment changes `current_role` only when the raw line length is
  greater than 10 characters (`FanMover.cpp:448-451`). `;TYPE:Brim` is
  exactly 10 characters and keeps the previous role.
- `GCodeReader::parse_line_internal` parses axis values with
  `fast_float::from_chars`, which rejects a leading `+`; `G1 X+50 Y0` has no
  `X` axis word, while Rust's `f32` parser accepts `+50`.

## Included and deferred

- **Included:** space-delimited `get_axis_value` numeric-prefix parsing for
  `S`/`P`/`T` (including comments directly after the value and tab
  non-matching), raw negative-`S` sign handling before percentage
  conversion, the `> 10` length gate for `;TYPE:` role changes, and
  rejection of a leading `+` in FanMover motion axis values.
- **Deferred:** out-of-range or missing `S`/`T` values whose `int16_t` cast
  is undefined in Native remain as documented; flavor variants stay
  deferred.

## Public parity cases

All committed fixtures derive from `tests/parity/fan-mixed-timing/control.3mf`
by preserving the source ZIP entries and changing only
`Metadata/project_settings.config`.

| Input | Derivation | Observed before the port |
|---|---|---|
| `s-comment` | `fan_speedup_time=0.5`, layer 0 template `G1 X0 Y0 F6000 / G1 X50 Y0 F6000 / M106 S255;fan on / G1 X100 Y0 F6000` | 2 differing lines; Ares did not treat `M106 S255;fan on` as a fan command |
| `s-comment-custom` | `fan_speedup_time=0`, `fan_kickstart=1`, layer 0 template with `M106 S255;fan on` inside `; custom gcode begin/end` | 3 differing lines; Ares missed the custom-gcode fan flush |
| `p-comment` | `fan_speedup_time=0.5`, layer 0 template `G1 X0 Y0 F6000 / G1 X50 Y0 F6000 / M106 P2;aux S255 / G1 X100 Y0 F6000` | 2 differing lines; Ares accepted `P2;aux` as absent P and treated S255 as the part fan |
| `negative-s` | `fan_speedup_time=0`, `fan_kickstart=1`, layer 0 template `G1 X0 Y0 F6000 / M106 S128 / G1 X25 Y0 F6000 / M106 S-1 / G1 X50 Y0 F6000 / G1 X100 Y0 F6000` | 8 differing lines; Ares converted `S-1` to 0% instead of keeping the kickstart |
| `role-length` | `fan_speedup_time=0.1`, `fan_speedup_overhangs=1`, layer 0 template with `;TYPE:Overhang wall` then `;TYPE:Brim` before `M106 S230` | 3 differing lines; Ares changed the role on the 10-character `;TYPE:Brim` |
| `plus-axis` | `fan_speedup_time=0.8`, layer 0 template `G1 X0 Y0 F6000 / G1 X+50 Y0 F6000 / G1 X100 Y0 F6000 / M106 S230 / G1 X150 Y0 F6000` | 2 differing lines; Ares parsed `X+50` and split the fan insertion on that line |

Run all committed cases in both the official and seeded lanes.
