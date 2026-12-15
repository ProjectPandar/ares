# Plate vectors in sliced 3MF exports

OrcaSlicer v2.5.0 (`40ecc66f7`) writes each valid sliced plate in
`src/libslic3r/Format/bbs_3mf.cpp:8715–8740`. Its metadata vectors can
have different lengths. A saved two-head project can have one nozzle
volume type, two diameters and three filament slots.

## Serialization

`bbs_3mf.cpp:576–583` writes integers in vector order with one space
between entries. The following fields keep their positions in the plate.

- At lines 8750–8760, `extruder_type` and `nozzle_volume_type` contain
  every numeric enum value in the export config. `PrintConfig.hpp:613–630`
  reserves nozzle volume value 4.
- After the printer model, `nozzle_diameters` uses the complete
  `nozzle_diameter` option (`bbs_3mf.cpp:8762–8765,8779–8780`).
  `Config.hpp:909–918,974–983` joins default-stream doubles with commas.
- `filament_maps` takes the plate map when nonempty and the project
  config map otherwise (`bbs_3mf.cpp:8802–8807`). `OrcaSlicer.cpp:6809,
  7117–7132` sets the plate map. `slic3r/GUI/PartPlate.cpp:5807–5820,8432`
  reads it back after automatic grouping.
- `limit_filament_maps` follows only when the processor has entries
  (`PartPlate.cpp:8476`, `bbs_3mf.cpp:8809–8813`). `GCode.cpp:3023–3030`
  uses the runtime print map and used filaments. `GCode/GCodeProcessor.cpp:
  2939–2944,3115–3121` starts with one zero per runtime slot and sets
  the physical restriction bit for each affected filament. On multiple
  heads `Print.cpp:4913–4946` takes the first clear bit in that filament's
  `filament_printable` mask among the first 32 installed heads. Unused
  slots retain zero. A project map with one entry can have two limits.

## Rust boundary and evidence

In `ares-core`, capture the config vectors and physical restrictions
in `project_slice/gcode_emit/archive.rs` and carry them through
`ArchivePlate` and `SlicedArchive`. `project/export/sliced/member.rs`
shares the final plate map with `project/export/xml/slice_info.rs`.
Replace the writer's constants, first-diameter projection and fixed
zero list. Keep model settings, plate JSON and filament sequence intact.
Move-derived area and height restrictions (`GCodeProcessor.cpp:3082–3111`),
nozzle grouping records, mixed filament records, warnings and timing are
separate work.

Run `export_3mf_sliced` in both parity lanes. Each new case asks Native
to save a tracked project, then slices the same save with both engines.
Compare stable reports and the five XML lines in wire order. Cover
unequal widths, nonzero enum values, automatic reassignment, restricted
and unused slots, and config fallback.
