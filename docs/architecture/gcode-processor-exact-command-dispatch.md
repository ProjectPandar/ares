# GCodeProcessor exact command-word dispatch: G29 and VM104/VM109

Source-cited rewrite slice of OrcaSlicer v2.5.0 `40ecc66f` command dispatch. The processor
recognizes command aliases by the exact command word (`G29`, `M622`, `M623`, `VM104`, `VM109`),
not by a string prefix.

## Upstream boundary

- **Command word:** `GCodeReader::GCodeLine::cmd()` (`GCodeReader.hpp:27-30`) returns the span from
  `skip_whitespaces` (`GCodeReader.hpp:193-197`, spaces and tabs only) to `skip_word`
  (`GCodeReader.hpp:198-202`), which stops at whitespace or an end-of-G-code-line character (`;`,
  CR, LF, NUL; `GCodeReader.hpp:189-192`).
- **Dispatch:** `GCodeProcessor::process_gcode_line` (`GCodeProcessor.cpp:4200-4218`) dispatches
  that command word through the command processor. The dispatch table registers exact keys:
  `"G29"` (`:2851`), `"M104"` (`:2862`), `"M109"` (`:2866`), `"VM104"` (`:2896`), `"VM109"`
  (`:2897`), `"M622"` (`:2898`) and `"M623"` (`:2899`). `G290` or `G29X0` is an unknown command;
  `G29.1` is a separate unknown command.
- **G29:** `process_G29` (`GCodeProcessor.cpp:6388-6397`) adds the one-shot 260 s bed-leveling
  synchronize when `!s_IsBBLPrinter || m_measure_g29_time` and `m_g29_time_added` is clear. The
  latch resets in `reset()` (`:3829`).
- **M622/M623:** `process_M622` (`:6950-6959`) sets `m_measure_g29_time` when `J` rounds to 1 and
  it is not already set; `process_M623` (`:6961-6965`) clears it. Both are exact dispatch keys.
- **VM104:** `process_VM104` (`:6602-6604`) calls `process_M104` (`:6594-6600`), which reads `S`
  into `m_extruder_temps[get_filament_id()]`; that value drives `MoveVertex::temperature`.
- **VM109:** `process_VM109` (`:6691-6693`) calls `process_M109` (`:6671-6689`), which on Klipper
  calls `simulate_st_synchronize()` (`:6674`), then updates `m_extruder_temps` from `R` (with
  optional `T` tool index) or `S`.

## Failure inventory on the Ares base

- `project_slice::gcode_emit::processor::estimate` uses `code.starts_with("G29") &&
  !code.starts_with("G29.")`, so `G290`/`G29A`/`G29X0` are treated as G29 and add the 260 s delay;
  `delays.rs` repeats the same prefix predicate.
- `estimate` matches `M622`/`M623` by prefix, so `M6220 J1` opens the BBL G29 gate and `M6230`
  closes it.
- `processor::moves` matches only `M104`/`M109`; `VM104` leaves the extruder temperature and
  therefore `MoveVertex::temperature` stale, and `VM109` leaves both the temperature and the
  Klipper temperature-wait synchronization stale.
- `estimate::commands::synchronizes_planner` recognizes Klipper `M109` but not `VM109`.

## Destination

- `processor/motion_util.rs`: one command-word helper implementing `GCodeLine::cmd()` over the
  comment-stripped, trimmed code string used by the processor.
- `processor/estimate.rs`, `processor/delays.rs`, `processor/estimate/commands.rs` and
  `processor/moves.rs`: use that helper or exact match for the affected commands; route
  `VM104`/`VM109` to the same handlers as `M104`/`M109`, including Klipper `VM109` planner
  synchronization.

## Included and deferred

- **Included:** exact-word dispatch and timing behavior for `G29`, `M622`, `M623`, `VM104` and
  `VM109`; exact command-word extraction following `GCodeReader::GCodeLine::cmd()`;
  `MoveVertex::temperature` updates and Klipper planner synchronization through the VM aliases.
- **Deferred:** unrelated prefix checks outside this slice (`M400`, `G4`, `M191`, sync tags)
  remain unchanged; no G-code output rewriting is added, so input lines pass through unchanged
  as upstream does.

## Verification

Native-backed parity tests in `orca_parity` compare Native and Ares on:
1. an Ender-3 project whose start G-code includes `G290` (exact-word G29 must not add the 260 s
   delay), and
2. a Klipper project whose start G-code uses `VM109` between moves (planner synchronization and
   timing must match Native), plus a pinning check on the Native processor's move temperatures for
   `VM104`/`VM109`.
