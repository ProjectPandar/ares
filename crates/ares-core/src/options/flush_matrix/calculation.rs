use crate::project::raw_settings::ProjectSettingsRaw;
use crate::{ExtruderType, NozzleVolumeType, Nullable, ProjectSettings};

use crate::options::{
    flush_volume::{calculate, rgba},
    project_variants,
};

/// `Sidebar::auto_calc_flushing_volumes_internal` (Plater.cpp:7029–7128):
/// initialize only the transitions touching one physical slot, from the primary colours. The
/// slot's transition into another slot is written only when that slot is not a support filament
/// (`Plater.cpp:7101-7125`).
pub(crate) fn initialize_slot(
    settings: &mut ProjectSettings,
    raw: &ProjectSettingsRaw,
    modified: usize,
    mixed: &[bool],
) {
    initialize_slot_on(
        settings,
        raw,
        modified,
        mixed,
        0..settings.project.print.flush_multiplier.0.len(),
    );
}

/// `Sidebar::auto_calc_flushing_volumes(-1, extruder_id)` (`Plater.cpp:7004-7034`): the
/// transitions of one nozzle's block, across every physical slot, after its flow type changes.
pub(crate) fn initialize_nozzle(
    settings: &mut ProjectSettings,
    raw: &ProjectSettingsRaw,
    nozzle: usize,
    mixed: &[bool],
) {
    let count = settings.filament.gcode.filament_colour.0.len();
    for modified in (0..count).filter(|&slot| mixed.get(slot) != Some(&true)) {
        initialize_slot_on(settings, raw, modified, mixed, nozzle..nozzle + 1);
    }
}

fn initialize_slot_on(
    settings: &mut ProjectSettings,
    raw: &ProjectSettingsRaw,
    modified: usize,
    mixed: &[bool],
    nozzles: std::ops::Range<usize>,
) {
    let filament = &settings.filament.gcode;
    let colours: Vec<_> = filament
        .filament_colour
        .0
        .iter()
        .map(|colour| rgba(colour))
        .collect();
    let support = &filament.filament_is_support.0;
    let count = colours.len();
    for nozzle in nozzles {
        let dataset = dataset(settings, raw, nozzle);
        let minima = minimum_volumes(settings, raw, nozzle);
        let segment = &mut settings.project.print.flush_volumes_matrix.0
            [nozzle * count * count..(nozzle + 1) * count * count];
        let is_support = |index| {
            support
                .get(index)
                .or_else(|| support.first())
                .is_some_and(|flag| flag.0)
        };
        let volume = |from: usize, to: usize| {
            if is_support(to) {
                return 230.0;
            }
            let minimum = minima
                .get(from)
                .or_else(|| minima.first())
                .copied()
                .unwrap_or_default();
            let computed = calculate(minimum, dataset, colours[from], colours[to]);
            f64::from(computed.max(if is_support(from) { 700 } else { 0 }))
        };
        let others = mixed
            .iter()
            .enumerate()
            .filter(|&(slot, &is_mixed)| slot != modified && !is_mixed);
        for (slot, _) in others {
            segment[slot * count + modified] = volume(slot, modified);
            if !is_support(slot) {
                segment[modified * count + slot] = volume(modified, slot);
            }
        }
    }
}

fn at<T>(values: &[T], index: usize) -> Option<&T> {
    values.get(index).or_else(|| values.first())
}

/// `DynamicPrintConfig::update_values_to_printer_extruders` (`PrintConfig.cpp:11702-11796`): the
/// variant column for `nozzle`'s current extruder type and flow type.
fn variant_index(
    settings: &ProjectSettings,
    raw: &ProjectSettingsRaw,
    nozzle: usize,
) -> Option<usize> {
    let printer = &settings.printer.gcode;
    if !raw.contains_key("printer_extruder_variant") || !raw.contains_key("printer_extruder_id") {
        return None;
    }
    let extruder = match at(&printer.extruder_type.0, nozzle)
        .copied()
        .unwrap_or_default()
    {
        ExtruderType::DirectDrive => "Direct Drive",
        ExtruderType::Bowden => "Bowden",
    };
    // PrintConfig.cpp:10889-10892: Hybrid uses Standard for preset lookup.
    let volume = at(&settings.project.gcode.nozzle_volume_type.0, nozzle)
        .copied()
        .unwrap_or(NozzleVolumeType::Standard);
    let volume = match volume {
        NozzleVolumeType::Standard | NozzleVolumeType::Hybrid => "Standard",
        NozzleVolumeType::HighFlow => "High Flow",
        NozzleVolumeType::TpuHighFlow => "TPU High Flow",
        NozzleVolumeType::E3dHighFlow => "E3D High Flow",
        NozzleVolumeType::ExtraHighFlow => "Extra High Flow",
    };
    let variant = format!("{extruder} {volume}");
    let groups = if raw.contains_key("extruder_variant_list") {
        settings
            .printer
            .remaining
            .extruder_variant_list
            .0
            .as_slice()
    } else {
        &[]
    };
    project_variants::get_index_for_extruder(
        ((nozzle + 1) as i32, &variant),
        Some(&printer.printer_extruder_id.0),
        &printer.printer_extruder_variant.0,
        groups,
        1,
    )
}

fn variant_value<'a, T>(
    values: &'a [T],
    raw: &ProjectSettingsRaw,
    variant: Option<usize>,
    nozzle: usize,
) -> Option<&'a T> {
    if raw.contains_key("printer_extruder_variant") {
        values.get(variant.unwrap_or(0)).or_else(|| values.first())
    } else {
        at(values, nozzle)
    }
}

pub(super) fn dataset(settings: &ProjectSettings, raw: &ProjectSettingsRaw, nozzle: usize) -> i32 {
    let printer = &settings.printer.gcode;
    let mut values = printer.nozzle_flush_dataset.0.clone();
    let has_variants = raw.contains_key("printer_extruder_variant");
    values.resize(
        if has_variants {
            printer.printer_extruder_variant.0.len().max(1)
        } else {
            1
        },
        Nullable::Value(crate::OrcaInt(0)),
    );
    let index = variant_index(settings, raw, nozzle)
        .filter(|&index| index < values.len())
        .unwrap_or(0);
    match values[index] {
        Nullable::Value(value) => value.0,
        Nullable::Nil => i32::MAX,
    }
}

// Pure extraction of Plater.cpp:1251–1314. CLI deliberately calls this for
// nozzle 0 before iterating all nozzles, not once per nozzle (3927).
pub(super) fn minimum_volumes(
    settings: &ProjectSettings,
    raw: &ProjectSettingsRaw,
    nozzle: usize,
) -> Vec<i32> {
    let printer = &settings.printer.gcode;
    let variant = variant_index(settings, raw, nozzle);
    let nozzle_volume = match variant_value(
        &settings.printer.remaining.nozzle_volume.0,
        raw,
        variant,
        nozzle,
    ) {
        Some(Nullable::Value(value)) => value.0 as i32,
        Some(Nullable::Nil) | None => 0,
    };
    let level = printer.enable_long_retraction_when_cut.0;
    let distance = variant_value(
        &printer.retraction_distances_when_cut.0,
        raw,
        variant,
        nozzle,
    )
    .map_or(0, |v| v.0 as i32);
    let active = variant_value(&printer.long_retractions_when_cut.0, raw, variant, nozzle)
        .is_some_and(|v| v.0);
    let overrides = &settings.filament.retract_overrides;
    (0..settings.filament.gcode.filament_diameter.0.len())
        .map(|i| {
            let mut retract = if level != 0 && active { distance } else { 0 };
            let filament_active = if raw.contains_key("filament_long_retractions_when_cut") {
                match at(&overrides.filament_long_retractions_when_cut, i) {
                    Some(Nullable::Value(value)) => u8::from(value.0),
                    Some(Nullable::Nil) => u8::MAX,
                    None => 0,
                }
            } else {
                0
            };
            if filament_active == 0 {
                retract = 0;
            } else if filament_active == 1 && level == 2 {
                retract = match at(&overrides.filament_retraction_distances_when_cut, i) {
                    Some(Nullable::Value(value)) => value.0 as i32,
                    Some(Nullable::Nil) | None => distance,
                };
            }
            (f64::from(nozzle_volume)
                - std::f64::consts::PI * 1.75 * 1.75 / 4.0 * f64::from(retract)) as i32
        })
        .collect()
}
