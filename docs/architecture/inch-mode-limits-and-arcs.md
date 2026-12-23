# Inch-mode machine limits and arc centres in the time estimate

## Upstream contract

OrcaSlicer 2.5.0 `GCodeProcessor::process_M201`
(`src/libslic3r/GCode/GCodeProcessor.cpp:6754-6778`) multiplies acceleration
values by `INCHES_TO_MM` when `m_units == EUnits::Inches` on every flavour except
RepRapSprinter and RepRapFirmware. `process_M203` (`:6780-6805`) keeps its
separate per-flavour factor. `process_G2_G3` (`:6073-6162`) builds the f32
`rel_center` from I/J or from the R arc centre, then scales it by
`INCHES_TO_MM` when in inch mode (`:6127-6129`); an R arc's centre is therefore
scaled after the already inch-scaled endpoints, matching Native.

## Rust boundary and scope

Port the factors into the Ares processor: `processor/motion/limits.rs`
(`update_axis_limits`) for M201, `processor/motion/arc.rs` for the shared f32
relative-centre calculation and scaling, and its callers in
`processor/motion/parse.rs`, `processor/motion.rs` (`motions_indexed`) and
`processor/arc_accounting.rs` for end-position unit scaling. The fast arc path
already requires millimetre units and stays untouched.

Included: M201 inch conversion by flavour, M203 unchanged, I/J arc centres scaled
once, R arc centres scaled after the R fit, arc end positions scaled in the id
accounting. Deferred: none in these handlers; G1 linear scaling already matches.

## Verification

Public Native-backed whole-output parity cases cover M201 in inch mode on
Marlin, Marlin2, Klipper and Repetier with RepRapFirmware as the no-conversion
control, plus G2 I/J and G2 R arcs in inch mode on Marlin. Both Native lanes are
run.
