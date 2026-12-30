//! The flushing volumes dialog's defaults and least volume per nozzle (`WipingDialog`,
//! `slic3r/GUI/WipeTowerDialog.cpp:335-401, 620-682`).
use super::calculation::{dataset, flush_column, minimum_volumes};
use crate::ProjectSettings;
use crate::options::flush_volume::{calculate, minimum_volume, rgba};
use crate::project::raw_settings::ProjectSettingsRaw;

/// `g_flush_volume_to_support` and `g_min_flush_volume_from_support`
/// (`libslic3r/FlushVolCalc.cpp:12-13`).
const TO_SUPPORT: i32 = 230;
const FROM_SUPPORT: i32 = 700;
/// `g_max_flush_volume` (`libslic3r/FlushVolCalc.cpp:15`).
pub(crate) const MAX_FLUSH_VOLUME: i32 = 20000;

/// `CalcFlushingVolumes(extruder_id)`: the p x p defaults over the `physical` slots, row by row.
/// Each slot flushes with its primary colour; the AMS multi-colour list is not ported.
pub(crate) fn default_matrix(
    settings: &ProjectSettings,
    raw: &ProjectSettingsRaw,
    nozzle: usize,
    physical: &[usize],
) -> Vec<f64> {
    let filament = &settings.filament.gcode;
    let dataset = dataset(settings, raw, nozzle);
    let minima = minimum_volumes(settings, raw, flush_column(settings, raw, nozzle));
    // `is_support_filament` is false past the slots (`GUI_App.cpp:10491-10496`).
    let is_support = |slot: usize| {
        filament
            .filament_is_support
            .0
            .get(slot)
            .is_some_and(|flag| flag.0)
    };
    let colour = |slot: usize| rgba(&filament.filament_colour.0[slot]);
    let volume = |from: usize, to: usize| {
        if from == to {
            return 0;
        }
        if is_support(to) {
            return TO_SUPPORT;
        }
        let minimum = minima.get(from).copied().unwrap_or_default();
        let volume = calculate(minimum, dataset, colour(from), colour(to)).max(0);
        if is_support(from) {
            volume.max(FROM_SUPPORT)
        } else {
            volume
        }
    };
    physical
        .iter()
        .flat_map(|&from| physical.iter().map(move |&to| f64::from(volume(from, to))))
        .collect()
}

/// `BuildTableObjStr`'s minimum for a nozzle: the least of its per-slot minimum volumes
/// (`get_min_flush_volumes`, `Plater.cpp:1252-1314`) and its dataset's least volume.
pub(crate) fn min_flush_volume(
    settings: &ProjectSettings,
    raw: &ProjectSettingsRaw,
    nozzle: usize,
) -> i32 {
    let from_nozzle = minimum_volumes(settings, raw, flush_column(settings, raw, nozzle))
        .into_iter()
        .min()
        .unwrap_or(i32::MAX);
    let from_data = minimum_volume(dataset(settings, raw, nozzle));
    from_nozzle.min(from_data)
}
