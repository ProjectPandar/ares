# Firmware retraction G10/G11 emulation in the time estimate

## Upstream contract

OrcaSlicer 2.5.0 `src/libslic3r/GCode/GCodeProcessor.cpp:6399-6425` implements
`process_G10` and `process_G11`. Each saves the modal `m_feedrate`, decrements
`m_g1_line_id`, and feeds a synthetic `G1` with an `E` word and a feedrate into
`process_G1`; `process_G1` increments the id again, so the net id change is zero
and the synthetic block keeps the current line id. The saved feedrate is then
restored, because firmware retraction must not change the modal feedrate of later
moves. The synthetic length and speed read
`this->m_parser.config().retraction_length`, `retraction_speed`,
`retract_restart_extra` and `deretraction_speed` at `m_extruder_id`
(`GCodeProcessor.cpp:6403-6404,6416-6417`), the active physical extruder set by
`process_filament_change` (`:7358,7427,7438`); `get_at` falls back to the first
entry before any tool is selected and for an out-of-range index.

## Rust boundary and scope

Port this into the Ares time-estimate processor: `processor/motion/firmware.rs`,
`processor/motion.rs`, `processor/motion/limits.rs`, `processor/retraction.rs`
(new), `processor/envelope.rs`, `processor/estimate.rs`, `processor.rs` and
`project_config_views/retract.rs` (read-only effective retraction values). The
per-extruder effective retraction vectors follow the same `filament_*` override
overlay the writer uses; the synthetic G1 looks them up by the active physical
extruder, as `FilamentChange::extruder_id` tracks it.

Included: modal feedrate restore for G10/G11, active-extruder lookup for length,
restart extra, retract and deretract speeds, zero net `g1_line_id` change, and the
synthetic block's seam/cache eligibility. Deferred: nothing in this handler; the
writer output path and tool-change timing already match Native.

## Verification

Public Native-backed whole-output parity cases compare the complete G-code on
RepRapFirmware fans/tool-code fixtures, Klipper and Marlin firmware-retraction
fixtures, and a per-extruder retraction difference fixture. Run in both the
official and seeded Native lanes.
