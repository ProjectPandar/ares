//! Parity coverage for `--info` substitution warnings across all config sources
//! (`OrcaSlicer.cpp:520-534,1724-1998,2204-2276,6330-6340`, `Model.cpp:515`,
//! `bbs_3mf.cpp:2235-2238,3053-3108`).
#![cfg(target_os = "linux")]

#[path = "cli_info_substitutions/combined.rs"]
mod combined;
#[path = "cli_info_substitutions/support.rs"]
mod support;

use std::{fs, path::Path};

use serde_json::json;

use crate::{OrcaRunner, load_settings_cli::preset_files};
use support::{
    STL_BYTES, SavedPatch, args_vec, build_plain, build_saved, case_dir, compare_info_case,
    patch_json_file, saved_all_three_sources,
};

#[test]
fn info_saved_3mf_all_three_sources_deduped_and_sorted() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let bytes = saved_all_three_sources();
    let warnings = compare_info_case(
        "saved-all3",
        0,
        |cwd| fs::write(cwd.join("in.3mf"), &bytes).unwrap(),
        &args_vec(&["--info", "--outputdir", "out", "in.3mf"]),
    );
    assert_eq!(
        warnings.len(),
        6,
        "expected 6 deduped warnings: {warnings:#?}"
    );
    assert_eq!(
        warnings.iter().filter(|w| w.contains("bogus_dup")).count(),
        1
    );
}

#[test]
fn info_saved_3mf_with_load_settings_and_filaments_order() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let bytes = build_saved(&SavedPatch {
        project: &[("sparse_infill_pattern", "bogus_proj_enum")],
        object: &[("bottom_surface_pattern", "bogus_obj_pat")],
        ..Default::default()
    });
    let presets_dir = case_dir("saved-presets-src");
    let presets = preset_files(
        presets_dir.path(),
        "Creality",
        "Creality Ender-3 0.4 nozzle",
    );
    patch_json_file(
        Path::new(&presets[0]),
        &[("gcode_flavor", json!("bogus_flavor"))],
    );
    patch_json_file(
        Path::new(&presets[1]),
        &[
            ("sparse_infill_pattern", json!("bogus_proc_enum")),
            ("detect_thin_wall", json!("bogus_bool")),
        ],
    );
    patch_json_file(
        Path::new(&presets[2]),
        &[("filament_z_hop_types", json!(["bogus_zhop"]))],
    );
    let load_settings = format!("{};{}", presets[0], presets[1]);
    let args = args_vec(&[
        "--info",
        "--load-settings",
        &load_settings,
        "--load-filaments",
        &presets[2],
        "--outputdir",
        "out",
        "in.3mf",
    ]);
    let warnings = compare_info_case(
        "saved-with-presets",
        0,
        |cwd| fs::write(cwd.join("in.3mf"), &bytes).unwrap(),
        &args,
    );
    assert_eq!(
        warnings.len(),
        6,
        "expected 2 3MF + 4 preset warnings: {warnings:#?}"
    );
}

#[test]
fn info_stl_with_valid_load_settings_and_filaments() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let presets_dir = case_dir("stl-presets-src");
    let presets = preset_files(
        presets_dir.path(),
        "Creality",
        "Creality Ender-3 0.4 nozzle",
    );
    patch_json_file(
        Path::new(&presets[0]),
        &[("gcode_flavor", json!("bogus_flavor"))],
    );
    patch_json_file(
        Path::new(&presets[1]),
        &[("sparse_infill_pattern", json!("bogus_proc_enum"))],
    );
    patch_json_file(
        Path::new(&presets[2]),
        &[("filament_z_hop_types", json!(["bogus_zhop"]))],
    );
    let load_settings = format!("{};{}", presets[0], presets[1]);
    let args = args_vec(&[
        "--info",
        "--load-settings",
        &load_settings,
        "--load-filaments",
        &presets[2],
        "--outputdir",
        "out",
        "part.stl",
    ]);
    let warnings = compare_info_case(
        "stl-with-presets",
        0,
        |cwd| fs::write(cwd.join("part.stl"), STL_BYTES).unwrap(),
        &args,
    );
    assert_eq!(
        warnings.len(),
        3,
        "expected 3 preset warnings: {warnings:#?}"
    );
}

#[test]
fn info_plain_3mf_model_settings_and_unmatched_layer_range_ordinal() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let plain = build_plain(
        &[("bottom_surface_pattern", "bogus_plain_ms")],
        Some((2, &[("enable_support", "bogus_plain_lcr")])),
    );
    let warnings = compare_info_case(
        "plain-unmatched-lcr",
        0,
        |cwd| fs::write(cwd.join("plain.3mf"), &plain).unwrap(),
        &args_vec(&["--info", "--outputdir", "out", "plain.3mf"]),
    );
    assert_eq!(
        warnings.len(),
        2,
        "expected ms + lcr warnings: {warnings:#?}"
    );
}

#[test]
fn info_multi_3mf_reports_all_positional_inputs_in_order() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let saved = saved_all_three_sources();
    let plain = build_plain(
        &[("bottom_surface_pattern", "bogus_second_ms")],
        Some((1, &[("enable_support", "bogus_second_lcr")])),
    );
    let warnings = compare_info_case(
        "multi-3mf",
        0,
        |cwd| {
            fs::write(cwd.join("first.3mf"), &saved).unwrap();
            fs::write(cwd.join("second.3mf"), &plain).unwrap();
        },
        &args_vec(&["--info", "--outputdir", "out", "first.3mf", "second.3mf"]),
    );
    assert_eq!(warnings.len(), 8, "expected 6 + 2 warnings: {warnings:#?}");
    assert!(warnings[0].contains("first.3mf"));
    assert!(warnings[6].contains("second.3mf"));
    assert!(warnings[7].contains("second.3mf"));
}
