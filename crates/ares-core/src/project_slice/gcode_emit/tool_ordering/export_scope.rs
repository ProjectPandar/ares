/// Whether ToolOrdering errors happen inside GCode export rather than
/// `Print::process`: by-object without a wipe tower skips the process-wide
/// ToolOrdering construction (`Print.cpp:3613-3625`).
pub(in crate::project_slice::gcode_emit) fn export_started(
    settings: &crate::ProjectSettings,
) -> bool {
    settings.process.print.print_sequence == crate::ProcessPrintSequence::ByObject
        && !crate::project::effective_config::usage::has_wipe_tower(
            settings,
            settings.filament.gcode.filament_diameter.0.len(),
        )
}
