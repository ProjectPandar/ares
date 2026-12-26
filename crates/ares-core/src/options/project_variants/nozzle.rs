use crate::{ExtruderType, ProjectSettings};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ProcessNozzle {
    pub(crate) physical: usize,
    pub(crate) volume: i32,
}

// PrintConfig.cpp:777–814,833–837. Hybrid is not a physical preset variant.
pub(crate) fn process_nozzle_config_index(
    settings: &ProjectSettings,
    nozzle: ProcessNozzle,
) -> usize {
    let variant = variant_string(&settings.printer.gcode.extruder_type.0, nozzle);
    let region = &settings.process.region;
    find_variant_index(
        &variant,
        i32::try_from(nozzle.physical).expect("validated physical extruder index") + 1,
        &region.print_extruder_variant.0,
        &region.print_extruder_id.0,
    )
}

/// `GCodeProcessor::get_machine_config_idx` (`GCodeProcessor.cpp:7765-7769`)
/// via `PrintConfig.cpp:833-838` `get_config_index_base` over
/// `printer_extruder_variant` / `printer_extruder_id`.
pub(crate) fn printer_machine_config_index(
    settings: &ProjectSettings,
    nozzle: ProcessNozzle,
) -> usize {
    let extruders = &settings.printer.gcode.extruder_type.0;
    if nozzle.physical >= extruders.len() {
        return 0;
    }
    let variant = variant_string(extruders, nozzle);
    let printer = &settings.printer.gcode;
    find_variant_index(
        &variant,
        i32::try_from(nozzle.physical).expect("validated physical extruder index") + 1,
        &printer.printer_extruder_variant.0,
        &printer.printer_extruder_id.0,
    )
}

fn variant_string(extruders: &[ExtruderType], nozzle: ProcessNozzle) -> String {
    let extruder = extruders
        .get(nozzle.physical)
        .or_else(|| extruders.first())
        .expect("validated physical extruder type");
    let extruder = match extruder {
        ExtruderType::DirectDrive => "Direct Drive",
        ExtruderType::Bowden => "Bowden",
    };
    match nozzle.volume {
        0 => format!("{extruder} Standard"),
        1 => format!("{extruder} High Flow"),
        3 => format!("{extruder} TPU High Flow"),
        5 => format!("{extruder} E3D High Flow"),
        6 => format!("{extruder} Extra High Flow"),
        _ => String::new(),
    }
}

// Print.cpp:5074-5107,5142 + PrintConfig.cpp:833-838: the filament-side
// column over filament_extruder_variant / normalized filament_self_index.
pub(crate) fn process_filament_config_index(
    settings: &ProjectSettings,
    nozzle: ProcessNozzle,
    filament: usize,
) -> usize {
    filament_config_index_in(
        &settings.printer.gcode.extruder_type.0,
        &settings.filament.gcode.filament_extruder_variant.0,
        &settings.project.preset.filament_self_index.0,
        nozzle,
        filament,
    )
}

pub(crate) fn filament_config_index_in(
    extruders: &[ExtruderType],
    variants: &[String],
    raw_ids: &[crate::OrcaInt],
    nozzle: ProcessNozzle,
    filament: usize,
) -> usize {
    if variants.is_empty() {
        return 0;
    }
    let normalized;
    let ids = if raw_ids.len() == variants.len() && raw_ids.iter().all(|id| id.0 > 0) {
        raw_ids
    } else {
        normalized = (0..variants.len())
            .map(|index| {
                let value = raw_ids.get(index).map_or(1, |id| id.0);
                crate::OrcaInt(if value <= 0 { 1 } else { value })
            })
            .collect::<Vec<_>>();
        normalized.as_slice()
    };
    let variant = variant_string(extruders, nozzle);
    find_variant_index(
        &variant,
        i32::try_from(filament).expect("validated filament index") + 1,
        variants,
        ids,
    )
}

fn find_variant_index(
    variant: &str,
    id: i32,
    variants: &[String],
    ids: &[crate::OrcaInt],
) -> usize {
    let same_id = |index: usize| {
        id < 0 || ids.is_empty() || ids.get(index).is_some_and(|value| value.0 == id)
    };
    variants
        .iter()
        .enumerate()
        .find_map(|(index, value)| (value == variant && same_id(index)).then_some(index))
        .or_else(|| {
            let count = if variants.is_empty() {
                ids.len()
            } else {
                variants.len()
            };
            (0..count).find(|&index| same_id(index))
        })
        .unwrap_or(0)
}
