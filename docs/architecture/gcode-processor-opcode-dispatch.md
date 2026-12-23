# GCodeProcessor exact config and motion opcode dispatch

OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` registers
every processor command handler under its uppercase spelling and its
all-lowercase spelling only (`src/libslic3r/GCode/GCodeProcessor.cpp:2833-2922`).
`GCodeLine::cmd()` returns the first word of the line verbatim
(`src/libslic3r/GCodeReader.hpp:27-30`), so dispatch matches the exact command
word; mixed-case spellings, prefixes such as `M2040`, and suffix variants do
not reach the handler.

## Upstream boundary

- Config handlers registered through the exact map: `M201`
  (`GCodeProcessor.cpp:6754-6778`), `M203` (`:6780-6811`), `M204`
  (`:6813-6855`), `M205` (`:6857-6888`), `M221` (`:6938-6948`) and `M566`
  (`:7026-7041`).
- Motion handlers registered through the exact map: `G0`/`G1`
  (`:5177-5180`, `:5206-5224`), `G2`/`G3` (`:6073-6374`), `G10`/`G11`
  (`:6399-6423`), `G20`/`G21` (`:6425-6433`), `G28` (`:6483-6517`),
  `G90`/`G91` (`:6519-6527`), `G92` (`:6529-6577`), `M82`/`M83`
  (`:6584-6592`).
- `SET_VELOCITY_LIMIT` is handled before the command map only when the
  flavor is Klipper, using `ascii_iequals(cmd, "SET_VELOCITY_LIMIT")`
  (`GCodeProcessor.cpp:4191-4219`, dispatch guard at `:4201-4207`). Its
  handler (`:6890-6936`) parses the parameter regex case-insensitively and
  sets the live `machine.acceleration = machine.travel_acceleration = value`
  for positive `ACCEL` without profile clamping (`:6914-6917`). On
  non-Klipper flavors the command has no registered handler and is ignored.
- `G4` (`:6377-6385`), `M400` and `M191` handlers are also dispatched by
  exact registered command word; prefix matches such as `G40` or `M4000`
  must not run their delays.

## Ares destination

- `crates/ares-core/src/project_slice/gcode_emit/processor/motion_util.rs`:
  add a shared exact-command helper accepting the uppercase spelling or its
  all-lowercase spelling only, never a prefix or mixed case.
- `processor/motion/config_commands.rs`: dispatch `M201`, `M203`, `M204`,
  `M205`, `M221`, `M566` by exact command word; handle `SET_VELOCITY_LIMIT`
  case-insensitively only on Klipper and leave non-Klipper limits untouched.
- `processor/motion/parse.rs`, `processor/motion/firmware.rs`,
  `processor/motion/arc.rs`, `processor/motion.rs`: dispatch `G0`, `G1`,
  `G2`, `G3`, `G10`, `G11`, `G20`, `G21`, `G28`, `G90`, `G91`, `G92`, `M82`,
  `M83` by exact command word, preserving lowercase behavior through the
  motion, arc, seam, and g1-id accounting.
- `processor/estimate.rs`, `processor/estimate/commands.rs`,
  `processor/delays.rs`: use the same exact command matching for motion
  command classification and delay/sync dispatch so lowercase motion
  commands and prefix rejection agree with Native.
- `processor/estimate/elapsed.rs`, `processor.rs`: keep the post-process
  export progress/move counter on uppercase `cmd_is` spelling
  (`GCodeReader.hpp:86-90`), with an exact word boundary, so lowercase
  commands are timed by the processor but do not advance export M73 markers.

## Included and deferred

- **Included:** exact uppercase/all-lowercase dispatch for the config and
  motion opcodes above; Klipper-only case-insensitive `SET_VELOCITY_LIMIT`
  with unclamped live `ACCEL`; exact `G4`/`M400`/`M191` delay dispatch;
  uppercase-only export progress counting (`GCodeReader.hpp:86-90`).
- **Deferred:** `G22`/`G23` move-vertex emission, worker-19-owned
  `G29`/`M622`/`M623`/`VM104`/`VM109` behavior, pressure-advance and
  temperature command lowercase dispatch, and G-code reader coordinate
  update semantics (chain 4).

## Public parity cases

Synthetic Ender-3 control variants derived from
`tests/parity/replay/ender3-classic.3mf` (Marlin) and
`tests/parity/merged-jerk-tolerance/equal-control.3mf` (Klipper), changing
only `before_layer_change_gcode` (and keeping the fixture's flavor):

| Case | Variant | Observed before the port |
|---|---|---|
| lowercase `m204 S1` | Marlin control | Native applies acceleration 1 (R32); Ares ignores lowercase and stays at R5 |
| `M2040 S1` prefix | Marlin control | Native ignores (R5); Ares `starts_with("M204")` applies S1 (R32) |
| lowercase `g1` moves | Marlin control | Native processes the three `g1` moves (R9); Ares ignores them (R5) |
| lowercase `set_velocity_limit ACCEL=1` | Klipper control | Native applies ACCEL 1 (R55); Ares exact-uppercase check ignores it (R5) |
| `SET_VELOCITY_LIMIT ACCEL=20000` | Marlin control | Native ignores the non-Klipper command; Ares applies clamped acceleration and changes travel timing |

Run all cases with both the official and seeded reference lanes.
