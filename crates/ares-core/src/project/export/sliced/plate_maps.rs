//! Plate config setters used by the CLI slice before writing model settings.
use super::super::{EffectivePlate, PlateMaps};

pub(super) fn plate_maps(
    preserve: bool,
    filament_map: &[i32],
    archive: &crate::SlicedArchive,
    record: Option<&EffectivePlate>,
) -> PlateMaps {
    use super::super::map_values;
    let mut maps = record.map(|p| p.maps.clone()).unwrap_or_default();
    // Single-extruder exports keep the saved/fallback map; multi-extruder manual
    // plates keep their stored `filament_maps` (`OrcaSlicer.cpp:6785-6867,7120-7130`).
    if preserve && (archive.extruder_count <= 1 || maps.0.is_none()) {
        maps.0 = Some(filament_map.to_vec());
    }
    if archive.extruder_count > 1 {
        // OrcaSlicer.cpp:6809,6825–6867,7123–7130 writes both automatic maps,
        // explicit manual heads and selected multi-nozzle manual volumes.
        let automatic = matches!(
            archive.filament_map_mode,
            crate::ProjectFilamentMapMode::AutoForFlush
                | crate::ProjectFilamentMapMode::AutoForMatch
        );
        if automatic || record.is_some_and(|p| p.manual_head) {
            maps.0 = Some(if automatic {
                archive.resolved_filament_map.clone()
            } else {
                archive
                    .saved_filament_maps
                    .clone()
                    .unwrap_or_else(|| archive.resolved_filament_map.clone())
            });
        }
        if automatic || record.is_some_and(|p| p.manual_volume) {
            maps.1 = Some(map_values(&archive.resolved_volume_map));
        }
    }
    maps
}
