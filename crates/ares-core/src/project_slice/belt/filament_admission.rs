use crate::{Project, project::effective_config::types::BoundedResolvedProjectConfig};

pub(super) fn admits_multiple_filaments(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    source: &crate::ProjectObject,
    object: &crate::ObjectOptions,
) -> bool {
    let settings = &resolved.views.full;
    // BeltPurge.cpp:48–61, Print.cpp:3614–3615: activation precedes the tool-change scan.
    if settings.printer.remaining.enable_belt_purge_tower.0 && object.belt_purge_tower_object.0 {
        return false;
    }
    if settings.project.print.nozzle_diameter.0.len() != 1
        || source.is_mm_painted(resolved.logical_filament_count)
    {
        return false;
    }
    let raw = &project.documents().project_settings_raw;
    let any_value = |key: &str, matches: fn(&str) -> bool| {
        raw.get(key).is_some_and(|values| {
            (0..values.len()).any(|index| {
                values
                    .element(index)
                    .and_then(|value| value.token())
                    .is_some_and(|value| value.split([';', ',']).any(matches))
            })
        })
    };
    !any_value("filament_is_mixed", |flag| matches!(flag, "1" | "true"))
        && !any_value("extruder_max_nozzle_count", |count| {
            count.parse::<i32>().is_ok_and(|count| count > 1)
        })
}
