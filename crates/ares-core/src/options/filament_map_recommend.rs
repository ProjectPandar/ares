//! `ToolOrdering::get_recommended_filament_maps` — the auto filament-map
//! assignment for `filament_map_mode < Manual`
//! (`ToolOrdering.cpp:1107-1215`), applied to the resolved config the way
//! `Print::update_filament_maps_to_config` (`Print.cpp:3166`) updates
//! `m_config` before G-code export.
//!
//! Multi-head recommendations run after actual layer usage is available in
//! `gcode_emit::tool_ordering::recommend`. This early phase preserves their
//! input maps; it only resolves the independent single-head route.

use crate::{OrcaInt, OrcaInts, ProjectFilamentMapMode, ProjectSettings};

/// OrcaSlicer.cpp:6937–6969: CLI auto-map preparation replaces per-head AMS counts.
pub(crate) fn prepare_multi_extruder_cli_defaults(
    settings: &mut ProjectSettings,
    extruder_count: usize,
) {
    if extruder_count <= 1
        || !matches!(
            settings.project.gcode.filament_map_mode,
            ProjectFilamentMapMode::AutoForFlush | ProjectFilamentMapMode::AutoForMatch
        )
    {
        return;
    }
    settings.project.gcode.extruder_ams_count.0 = vec!["1#0|4#1".to_owned(); extruder_count];
}

pub(crate) fn apply_recommended_filament_map(
    settings: &mut ProjectSettings,
    extruder_count: usize,
) {
    // ToolOrdering.cpp:1770-1794 returns before the master-seeded map in manual modes.
    if extruder_count != 1
        || matches!(
            settings.project.gcode.filament_map_mode,
            ProjectFilamentMapMode::Manual | ProjectFilamentMapMode::NozzleManual
        )
    {
        return;
    }
    let filament_count = settings.filament.gcode.filament_colour.0.len().max(1);
    let master = settings.printer.gcode.master_extruder_id.0;
    settings.project.gcode.filament_map.0 = vec![OrcaInt(master); filament_count];
}

/// ToolOrdering.cpp:1171-1173,1200-1206 and FilamentGroup.cpp:40-50.
/// Used IDs have already passed collect_extruders and handle_dontcare.
pub(crate) fn used_tpu_map(
    settings: &ProjectSettings,
    used: &[usize],
    is_bbl: bool,
) -> Option<OrcaInts> {
    if settings.project.gcode.filament_map_mode == ProjectFilamentMapMode::Manual
        || settings.project.print.nozzle_diameter.0.len() != 2
        || !is_bbl
    {
        return None;
    }
    let types = &settings.filament.gcode.filament_type.0;
    let tpu = used
        .iter()
        .copied()
        .filter(|&id| crate::options::vector_at::str_def(types, id, "filament_type") == "TPU")
        .collect::<Vec<_>>();
    if tpu.is_empty() {
        return None;
    }
    let master = settings.printer.gcode.master_extruder_id.0;
    let mut map = vec![OrcaInt(3 - master); settings.filament.gcode.filament_colour.0.len()];
    for id in tpu {
        map[id] = OrcaInt(master);
    }
    Some(OrcaInts(map))
}

/// ToolOrdering.cpp:102–115,3095: check used filaments only, on BBL only.
pub(crate) fn check_filament_printable_after_group<'a>(
    settings: &'a ProjectSettings,
    used: &[usize],
    is_bbl: bool,
) -> Result<(), (usize, &'a str, i32)> {
    check_filament_printable_with_extruders(settings, used, is_bbl, |id| {
        settings.project.gcode.filament_map.0[id].0 - 1
    })
}

/// Same check on a derived grouping map. An invalid nozzle id maps to
/// extruder `-1` (ToolOrdering.cpp:3094) and cannot match any printable bit.
pub(crate) fn check_filament_printable_with_extruders<'a>(
    settings: &'a ProjectSettings,
    used: &[usize],
    is_bbl: bool,
    extruder_of: impl Fn(usize) -> i32,
) -> Result<(), (usize, &'a str, i32)> {
    if !is_bbl {
        return Ok(());
    }
    let filament = &settings.filament.gcode;
    for &id in used {
        let nozzle = extruder_of(id);
        // ConfigOptionVector::get_at falls back to the first value beyond its vector.
        let status = filament
            .filament_printable
            .0
            .get(id)
            .unwrap_or(&filament.filament_printable.0[0])
            .0;
        let printable = u32::try_from(nozzle)
            .ok()
            .filter(|&bit| bit < 32)
            .is_some_and(|bit| status >> bit & 1 != 0);
        if !printable {
            let kind =
                crate::options::vector_at::str_def(&filament.filament_type.0, id, "filament_type");
            return Err((id, kind, nozzle));
        }
    }
    Ok(())
}
