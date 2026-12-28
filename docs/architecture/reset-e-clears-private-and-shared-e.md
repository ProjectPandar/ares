# reset_e clears both extruder E fields

`Extruder::reset_E()` (`OrcaSlicer/src/libslic3r/Extruder.hpp:48`) clears both
`m_E` and `m_share_E[extruder_id()]`. `GCodeWriter::reset_e` calls it after its
`E()` zero test and flavor exclusion (`GCodeWriter.cpp:726-745`). A placeholder
assignment `{e_position[0] = 5}` in a custom-G-code template goes through
`GCode::placeholder_parser_process` (`GCode.cpp:5402-5407`) and writes
`Extruder::set_position`, which sets `m_E`; after a following retraction or
single-extruder multi-material toolchange, `reset_E` must therefore clear the
private `m_E` as well as the shared per-head E slot. The next template reading
`e_position[0]` sees `0`, not `5`.

Ares maps these fields onto `ExtruderState`: `e_position` is the shared
per-head slot and `private_e_position` is the extruder's `m_E`
(`crates/ares-core/src/project_slice/gcode_emit/motion/extruder_state.rs`,
`motion/extruder_registry.rs`). `gcode_emit::motion::travel::wipe_sequence::reset_e`
must clear both fields when it resets, while keeping the existing flavor and
`is_zero(E()) && !force` suppression. This affects only templates that assign
`e_position`; ordinary motion and relative-E output are unchanged.
