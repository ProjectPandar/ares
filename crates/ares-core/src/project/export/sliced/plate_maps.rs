//! Plate-block `filament_maps` source for sliced exports.

/// The exported plate block carries `filament_maps` when the loaded archive
/// is an already-sliced plate (`preserve`, the pre-e4ab gate): Native
/// re-emits the applied plate map for sliced-valid plates
/// (`bbs_3mf.cpp:8512-8515` reads it from the plate config, which the
/// sliced-plate load populates) and stays silent for unsliced inputs.
/// OrcaSlicer.cpp:7117-7126: on multi-extruder printers in an auto map
/// mode the CLI slice reads the resolved grouping back onto the plate
/// (`set_filament_maps(print_fff->get_filament_maps())`) instead, so the
/// resolved map wins there. Manual modes keep the preserved map
/// (`:6720-6809` setters need a CLI extra-config `filament_map`, which
/// these exports do not carry), and single-extruder printers never take
/// the setter.
pub(super) fn plate_maps(
    preserve: bool,
    filament_map: &[i32],
    archive: &crate::SlicedArchive,
) -> Option<Vec<i32>> {
    let automatic = matches!(
        archive.filament_map_mode,
        crate::ProjectFilamentMapMode::AutoForFlush | crate::ProjectFilamentMapMode::AutoForMatch
    );
    if archive.extruder_count > 1 && automatic && !archive.resolved_filament_map.is_empty() {
        Some(archive.resolved_filament_map.clone())
    } else {
        preserve.then(|| filament_map.to_vec())
    }
}
