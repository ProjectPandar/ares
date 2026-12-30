use super::value::{Config, Value};
use crate::project::effective_config::types::BoundedResolvedProjectConfig;

// GCode.cpp:3421,6733,10900–10919: initialize and refresh the template maps
// from the published grouping, independently of the serialized config block.
pub(super) fn insert_maps(
    config: &mut Config,
    resolved: &BoundedResolvedProjectConfig,
    filament_map_layers: bool,
) {
    if resolved.views.full.project.gcode.filament_map_mode
        != crate::ProjectFilamentMapMode::NozzleManual
    {
        return;
    }
    let Some(maps) = resolved.published_maps.as_ref() else {
        return;
    };
    if maps.extruders.0.is_empty() {
        if filament_map_layers {
            config.insert("filament_map", Value::List(Vec::new()));
        }
        return;
    }
    for (name, map) in [
        ("filament_map", &maps.extruders),
        ("filament_volume_map", &maps.volumes),
        ("filament_nozzle_map", &maps.nozzles),
    ] {
        config.insert(
            name,
            Value::List(
                map.0
                    .iter()
                    .map(|id| Value::Integer(i64::from(id.0)))
                    .collect(),
            ),
        );
    }
}
