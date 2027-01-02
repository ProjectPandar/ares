//! `GLCanvas3D::is_flushing_matrix_error` (`GLCanvas3D.cpp:12850-12865`) and
//! `has_zero_flush_volume_for_used_filaments` (`PrintConfig.hpp:2732-2777`).

use crate::ProjectSettings;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;

pub(super) const TEXT: &str = "Partial flushing volume set to 0. Multi-color printing may cause color mixing in models. Please readjust flushing settings.";

pub(super) fn check(
    settings: &ProjectSettings,
    is_bbl: bool,
    project_config: &DynamicPrintConfig,
    used: &[i32],
) -> Option<String> {
    let show_buttons = settings.printer.gcode.single_extruder_multi_material.0 || is_bbl;
    if !show_buttons || used.len() < 2 {
        return None;
    }
    let matrix = project_config.option("flush_volumes_matrix");
    let multipliers = project_config.option("flush_multiplier");
    has_zero_for_used(matrix.floats(), multipliers.floats(), used).then(|| TEXT.to_owned())
}

fn has_zero_for_used(matrix: &[f64], multipliers: &[f64], used: &[i32]) -> bool {
    if used.len() < 2 || multipliers.is_empty() || !matrix.len().is_multiple_of(multipliers.len()) {
        return false;
    }
    let matrix_len = matrix.len() / multipliers.len();
    let row_len = (matrix_len as f64).sqrt() as usize;
    if row_len < 2 || row_len * row_len != matrix_len {
        return false;
    }
    let mut filtered: Vec<i32> = Vec::new();
    for &filament in used {
        if filament <= 0 || filament as usize > row_len || filtered.contains(&filament) {
            continue;
        }
        filtered.push(filament);
    }
    if filtered.len() < 2 {
        return false;
    }
    if multipliers.contains(&0.0) {
        return true;
    }
    (0..multipliers.len())
        .any(|nozzle| block_has_zero(matrix, nozzle * matrix_len, row_len, &filtered))
}

fn block_has_zero(matrix: &[f64], block: usize, row_len: usize, filtered: &[i32]) -> bool {
    filtered.iter().any(|&from| {
        filtered.iter().any(|&to| {
            from != to
                && matrix.get(block + (from as usize - 1) * row_len + (to as usize - 1))
                    == Some(&0.0)
        })
    })
}
