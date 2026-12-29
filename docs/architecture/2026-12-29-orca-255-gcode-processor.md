# OrcaSlicer v2.5.5 G-code processor state, timing, and preview values

## Upstream boundary

The v2.5.5 target (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`) changes
`src/libslic3r/GCode/GCodeProcessor.cpp` and `GCodeProcessor.hpp`. The Ares
counterpart is the modular
`crates/ares-core/src/project_slice/gcode_emit/processor/` processor.

- `a6187a66` (`GCodeProcessor.cpp:6534-6548` v2.5.5): RepRapFirmware `G10`
  with `P/R/S/L/X/Y/Z` is a temperature/offset/workplace command, not a
  firmware retraction; `S` with optional `P` updates that heater's preview
  temperature clamped at 0.
- `a6433c4e` (`:1323-1326` v2.5.5): the `; estimated first layer printing
  time` comment prints `TimeMachine::first_layer_time`, not the start
  G-code's `prepare_time`, for normal and silent modes.
- `f1957297` (`:3767` v2.5.5): `GCodeProcessor::reset` initialises
  `m_pressure_advance` to 0; Ares already starts the recorder at 0 and its
  comment now cites the defined v2.5.5 state.
- `bf41994f` (`:5549-5555,5576-5604,5701-5706,6344-6398` v2.5.5): on
  Bambu Lab printers (`s_IsBBLPrinter`, non-Klipper) each `G2/G3` chord is
  described as a smooth arc: chord entry/exit directions use the arc
  tangents, every chord is capped by `sqrt(acceleration*radius)`, the
  first chord keeps the ordinary junction and the remaining chords connect
  through the previous chord's feedrate rather than jerk corners.
- `3ba8b24a` (`:2794-2845,4311-4332` v2.5.5): leading spaces/tabs before a
  reserved tag, `;VG1`/`;VM*` virtual command, or tag comment are skipped,
  so indented virtual commands and tags affect timing, volume accounting,
  seam/feature state, and custom tag detection.
- `04a79b69` (`:4294-4303,6742-6810,3741` v2.5.5): Klipper
  `SAVE_GCODE_STATE` stores G92 offsets, axis-origin/position-known flags
  and endpoint, absolute/relative modes, and feedrate under `NAME`;
  `RESTORE_GCODE_STATE` restores them, with `MOVE=1` producing a travel
  move at `MOVE_SPEED` (mm/s) or the restored feedrate, a trailing comment
  ignored, and an unknown name changing nothing. An unknown name returns
  before `process_G1`, so it does not consume a G1 line id and does not
  overwrite the recorder feedrate; a known `MOVE=1` restores the recorder
  feedrate to the saved state after its move block.
- `ea75bf0e` (`:3190,3385-3386,3834-3851,6738-6763,6896-6908,7338-7362`
  v2.5.5): a `T` in `M104`/`M109` changes the temperature of the named
  filament only when the printer is not Bambu/IDEX, the tool equals the
  last selected tool (or current filament before any `T`), and that
  filament exists; otherwise the current filament temperature is updated.
- `e814fc2d` (`:1243-1249` v2.5.5): `disable_m73` also suppresses the
  fractional `M73 C` line before a non-final pause stop.

These commits share `GCodeProcessor.cpp` with other packages. The tower
filament accounting hunks (`767e4008`, `b4f0b41b`) remain at the
`used_filaments.rs`/`process_G1`/`process_filaments` boundary, and the belt
open-edge hunks (`cb966ef9`) remain at the printable-area boundary; this
change does not duplicate those responsibilities.

## Ares boundary

- `processor/motion.rs` carries per-block optional smooth-arc data;
  `motion/arc.rs`, `estimate/fast_arc.rs`, and `motion/planner/{mod,junction}.rs`
  apply tangent entry/exit, radius feedrate limit, and chord junction rules.
  `MotionState` gains `bbl_printer`, Klipper state storage and restore, and
  the `G10` RepRapFirmware admission gate in `motion/firmware.rs`/`parse.rs`.
- `processor/estimate/session.rs` and `motion.rs` integrate Klipper
  save/restore with the G1 counter and seam/timing pipeline;
  `motion/klipper_state.rs` owns the named state and `MOVE=1` travel.
- `moves/commands.rs` owns line command/temperature parsing;
  `moves.rs`/`moves/timing.rs` hold the selected-tool, IMEX, and BBL flags.
  In `moves/tags.rs`, `virtual_motion.rs`, `estimate/seam.rs`, and
  `printable_area/tracker.rs`, indented comment lines use the same tag and
  virtual-command paths as unindented ones.
- `processor/export_stream.rs` uses the first-layer estimate in the
  timeline comment; `processor/stop_times.rs` honours `disable_m73` in the
  fractional pause branch. Move temperatures and pressure advance continue
  to flow through the existing raw/preview buffers.

## Included and deferred

Included: the eight upstream commits above with CLI G-code witnesses for
the timing/comment/M73/indent/Klipper changes and public processor preview
tests for the temperature and pressure-advance state. Deferred: tower
filament accounting and belt open-edge processor changes owned by other
packages, and the seeded v2.5.5 probe lane until its reference exists.

Review follow-up (own commits):
- Smooth-arc `exit_direction` copies the pre-tangent enter direction before the
  first chord's start tangent replaces it (`GCodeProcessor.cpp:5543-5558`).
- `smooth_tangent` returns the unnormalized zero vector when the radial length
  is zero, matching Eigen `normalized()` for an arc ending at its centre.
- `selected_tool` follows every `process_T` caller: the manual
  `; MANUAL_TOOL_CHANGE T<n>` tag when `manual_filament_change` is on, and
  `M108 T<n>` (Sailfish) / `M135 T<n>` (MakerWare); `M1020` still does not.
- Klipper `MOVE_SPEED` parses the leading C++ float prefix via `cxx_stof`.
