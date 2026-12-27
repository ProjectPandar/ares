//! Cases found by the option sweep over models with more than 16000 triangles.

use std::{ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use super::{compare_slice, temp_root};
use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root},
};

#[path = "large_models/arachne_transition_rest_rounding.rs"]
mod arachne_transition_rest_rounding;
#[path = "large_models/arachne_zero_min_length_factor.rs"]
mod arachne_zero_min_length_factor;
#[path = "large_models/auto_lift_plate_frame_overhang_clip.rs"]
mod auto_lift_plate_frame_overhang_clip;
#[path = "large_models/classic_one_wall_first_layer_zero_loops.rs"]
mod classic_one_wall_first_layer_zero_loops;
#[path = "large_models/concentric_no_overlap_subject_bbox_clip.rs"]
mod concentric_no_overlap_subject_bbox_clip;
#[path = "large_models/curled_curvature_f32_walk.rs"]
mod curled_curvature_f32_walk;
#[path = "large_models/gap_fill_loop_start.rs"]
mod gap_fill_loop_start;
#[path = "large_models/inward_wipe_direction.rs"]
mod inward_wipe_direction;
#[path = "large_models/mirrored_slice_volume_winding.rs"]
mod mirrored_slice_volume_winding;
#[path = "large_models/rectilinear_vertical_line_validation.rs"]
mod rectilinear_vertical_line_validation;
#[path = "large_models/region_expansion_wave_seeds_recovery.rs"]
mod region_expansion_wave_seeds_recovery;
#[path = "large_models/retract_crossing_internal_bbox_clip.rs"]
mod retract_crossing_internal_bbox_clip;
#[path = "large_models/seam_bvh_centroid.rs"]
mod seam_bvh_centroid;
#[path = "large_models/seam_bvh_centroid_rounding.rs"]
mod seam_bvh_centroid_rounding;
#[path = "large_models/short_travel_acceleration.rs"]
mod short_travel_acceleration;
#[path = "large_models/steep_overhang.rs"]
mod steep_overhang;
#[path = "large_models/tree_lost_branch_message.rs"]
mod tree_lost_branch_message;
#[path = "large_models/vertical_shell_nearby_filter.rs"]
mod vertical_shell_nearby_filter;

/// Position of a preset in the list `preset_files` returns.
#[derive(Clone, Copy, PartialEq)]
enum Preset {
    Process = 1,
    Filament = 2,
}

/// Slices an upstream model path with the printer's stock presets and the
/// given process keys changed, and compares the complete output.
fn compare_changed_process_path(
    runner: &OrcaRunner,
    label: &str,
    printer: (&str, &str),
    changes: &[(&str, &str)],
    model_path: &Path,
) {
    let changes = changes
        .iter()
        .map(|(key, value)| (Preset::Process, *key, json!(value)))
        .collect::<Vec<_>>();
    compare_changed_presets_path(runner, label, printer, &changes, model_path);
}

/// Slices an upstream test model with the printer's stock presets and the
/// given process keys changed, and compares the complete output.
fn compare_changed_process(
    runner: &OrcaRunner,
    label: &str,
    printer: (&str, &str),
    changes: &[(&str, &str)],
    model: &str,
) {
    compare_changed_process_path(
        runner,
        label,
        printer,
        changes,
        &repo_root().join("OrcaSlicer/tests/data").join(model),
    );
}

/// Like `compare_changed_process`, with keys of the process and of the first
/// filament preset.
fn compare_changed_presets(
    runner: &OrcaRunner,
    label: &str,
    printer: (&str, &str),
    changes: &[(Preset, &str, Value)],
    model: &str,
) {
    compare_changed_presets_path(
        runner,
        label,
        printer,
        changes,
        &repo_root().join("OrcaSlicer/tests/data").join(model),
    );
}

fn compare_changed_presets_path(
    runner: &OrcaRunner,
    label: &str,
    (vendor, printer): (&str, &str),
    changes: &[(Preset, &str, Value)],
    model_path: &Path,
) {
    let root = temp_root(&format!("sweep-large-{label}-"));
    compare_changed_presets_at(runner, &root, (vendor, printer), changes, model_path);
}

/// Slices a caller-supplied model file with the printer's stock presets and
/// the given process keys changed, and compares the complete output.
fn compare_changed_process_file(
    runner: &OrcaRunner,
    root: &Path,
    printer: (&str, &str),
    changes: &[(&str, &str)],
    model_path: &Path,
) {
    let changes = changes
        .iter()
        .map(|(key, value)| (Preset::Process, *key, json!(value)))
        .collect::<Vec<_>>();
    compare_changed_presets_at(runner, root, printer, &changes, model_path);
}

fn compare_changed_presets_at(
    runner: &OrcaRunner,
    root: &Path,
    (vendor, printer): (&str, &str),
    changes: &[(Preset, &str, Value)],
    model_path: &Path,
) {
    let mut presets = preset_files(root, vendor, printer);
    for preset in [Preset::Process, Preset::Filament] {
        let mut fields: Value =
            serde_json::from_slice(&fs::read(&presets[preset as usize]).unwrap()).unwrap();
        for (_, key, value) in changes.iter().filter(|(owner, ..)| *owner == preset) {
            fields[*key] = value.clone();
        }
        let path = root.join(format!("changed-{}.json", preset as usize));
        fs::write(&path, serde_json::to_vec(&fields).unwrap()).unwrap();
        presets[preset as usize] = path.to_str().unwrap().to_owned();
    }
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{};{}", presets[0], presets[1]).into(),
        "--load-filaments".into(),
        presets[2].clone().into(),
        model_path.as_os_str().to_os_string(),
    ]
    .map(OsString::from);
    compare_slice(runner, root, &argv);
}
