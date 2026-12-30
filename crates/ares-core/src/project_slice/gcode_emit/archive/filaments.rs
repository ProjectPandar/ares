use crate::gcode_processor::FilamentInfo;
use crate::{PrintEstimatedStatistics, ProjectSettings};

pub(super) fn slice_filaments_info(
    statistics: &PrintEstimatedStatistics,
    settings: &ProjectSettings,
    mut nozzles: Vec<crate::gcode_processor::FilamentNozzles>,
) -> Vec<FilamentInfo> {
    // bbs_3mf.cpp:729-785: one record per processor filament with a
    // nonzero accumulated volume; OrcaSlicer.cpp:7417-7426 stamps
    // each colour as filament_colour.get_at(id) (Config.hpp:676-680:
    // front element for an out-of-range id; the list is non-empty
    // because an empty palette is rejected at load).
    let filament = &settings.filament.gcode;
    let colours = &filament.filament_colour.0;
    let get_at = |values: &[crate::OrcaFloat], id: usize| {
        f64::from(values.get(id).unwrap_or(&values[0]).0 as f32)
    };
    statistics
        .total_volumes_per_extruder
        .iter()
        .enumerate()
        .filter(|(_, volume)| **volume != 0.0)
        .map(|(id, &volume)| {
            // bbs_3mf.cpp:736-741: per-filament diameter/density
            // from the processor vectors, which are these config
            // vectors read with the same get_at fallback
            // (GCodeProcessor.cpp:3207-3209; gcode_processor.rs
            // apply_filament_config). Section below EPSILON
            // (libslic3r.h:57) yields zero metres.
            let diameter = get_at(&filament.filament_diameter.0, id);
            let density = get_at(&filament.filament_density.0, id);
            let section = std::f64::consts::PI * (0.5 * diameter).powi(2);
            FilamentInfo {
                id: id as u32,
                nozzle: nozzles.get_mut(id).map(std::mem::take).unwrap_or_default(),
                filament_type: record_filament_type(
                    &filament.filament_type.0,
                    &filament.filament_is_support.0,
                    id,
                ),
                color: colours.get(id).unwrap_or(&colours[0]).clone(),
                filament_id: settings
                    .project
                    .gcode
                    .filament_ids
                    .0
                    .get(id)
                    .or_else(|| settings.project.gcode.filament_ids.0.first())
                    .cloned()
                    .unwrap_or_default(),
                used_m: if section < 1e-4 {
                    0.0
                } else {
                    0.001 * volume / section
                },
                used_g: volume * density * 0.001,
                used_for_object: statistics
                    .model_volumes_per_extruder
                    .get(id)
                    .is_some_and(|volume| *volume > 1e-4),
                used_for_support: statistics
                    .support_volumes_per_extruder
                    .get(id)
                    .is_some_and(|volume| *volume > 1e-4),
            }
        })
        .collect()
}

fn record_filament_type(types: &[String], supports: &[crate::OrcaBool], id: usize) -> String {
    // PrintConfig.cpp:10696-10768 get_filament_type, reachable
    // arms from the typed settings: raw type at get_at(id)
    // (empty list yields ""), with the support-material remap
    // PLA -> PLA-S and PA -> PA-S when filament_is_support says
    // support (an empty support list counts as not support).
    // The GFS00/GFS01 arm reads a singular "filament_id" option
    // that is never registered (only "filament_ids" is, at
    // PrintConfig.cpp:3640), so no loaded config reaches it.
    let Some(raw) = crate::options::vector_at::opt(types, id) else {
        return crate::options::vector_at::default_str("filament_type").to_owned();
    };
    let is_support = crate::options::vector_at::bool_def(supports, id, "filament_is_support");
    crate::options::effective_filament_type(None, raw, is_support).value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn support_petg_with_project_gfs00_id_stays_petg() {
        let mut settings = ProjectSettings::default();
        settings.filament.gcode.filament_colour.0 = vec!["#FFFFFF".to_owned()];
        settings.filament.gcode.filament_diameter.0 = vec![crate::OrcaFloat(1.75)];
        settings.filament.gcode.filament_density.0 = vec![crate::OrcaFloat(1.24)];
        settings.filament.gcode.filament_type.0 = vec!["PETG".to_owned()];
        settings.filament.gcode.filament_is_support.0 = vec![crate::OrcaBool(true)];
        settings.project.gcode.filament_ids.0 = vec!["GFS00".to_owned()];
        let statistics = PrintEstimatedStatistics {
            total_volumes_per_extruder: vec![1.0],
            ..Default::default()
        };
        let info = slice_filaments_info(&statistics, &settings, Vec::new());
        assert_eq!(info[0].filament_type, "PETG");
    }
}
