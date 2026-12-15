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
    if preserve {
        maps.0 = Some(map_values(filament_map));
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
            maps.0 = Some(map_values(&archive.resolved_filament_map));
        }
        if automatic || record.is_some_and(|p| p.manual_volume) {
            maps.1 = Some(map_values(&archive.resolved_volume_map));
        }
    }
    maps
}
