# Processor prepare-stage role-tag matching

## Upstream boundary

Port `OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp`:

- `:4430-4435`: on a role tag, upstream sets `m_processing_start_custom_gcode = (m_extrusion_role == erCustom && m_g1_line_id == 0)`. The role tag string is printer-family specific (`GCodeProcessor.cpp:107-137`, `GCodeProcessor.hpp:623-657`): `" FEATURE: "` for BBL printers (`Reserved_Tags`) and `"TYPE:"` for compatible/non-BBL printers (`Reserved_Tags_compatible`). A compatible print ignores `; FEATURE: ...` lines as role tags; only `;TYPE:...` changes the role.
- `:5456-5460,5878-5880,7378-7380,7502-7504`: motion, arc, and tool-change/ filament-change blocks copy `m_processing_start_custom_gcode` into `block.flags.prepare_stage`.
- `:651-652`: `prepare_time` sums block times whose `prepare_stage` flag is set.
- `:6016-6022` and `GCodeProcessor.cpp:651`: the same prepare sum feeds `plate_N.statistics.json` `summary.prepare_time`; the header `; estimated first layer printing time` is formatted from it in `processor/export_stream.rs:284`.

## Ares destination boundary

`crates/ares-core/src/project_slice/gcode_emit/processor/estimate/fast_comment.rs:56-66` and `session.rs:172-179` currently treat both `; FEATURE:` and `;TYPE:` lines as role tags on every printer and derive `prepare_stage` from `saw_motion_command`. Match the role prefix selected by `bbl_printer` and set prepare state from `g1_line_id == 0` and role `Custom`; remove the now-unused motion-command flag.

On a non-BBL Type-1 wipe-tower print the G-code starts with `;TYPE:Custom` followed by `; FEATURE: Prime tower` blocks. Native keeps prepare active until the next `;TYPE:...`, while Ares ended it at the first `; FEATURE:` line, under-reporting both the header first-layer time and `summary.prepare_time`.

## Included and deferred

Included: BBL and compatible role-tag selection, prepare-stage start/end on custom role tags, header duration, and `plate_N.statistics.json` prepare time.

Deferred: other processor timing stages and tag families; no change to emitted G-code or motion estimation.
