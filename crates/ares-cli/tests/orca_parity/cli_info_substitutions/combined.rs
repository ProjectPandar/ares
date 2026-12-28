//! Parity coverage for `--info` combined with export/slice actions and failing
//! preset resolution (`OrcaSlicer.cpp:1992,2238-2264,6330-6340`).

use std::{fs, path::Path};

use serde_json::json;

use super::support::{
    STL_BYTES, SavedPatch, args_vec, build_saved, case_dir, compare_info_case, patch_json_file,
    saved_all_three_sources,
};
use crate::{OrcaRunner, load_settings_cli::preset_files};

fn write_standalone_and_failing_presets(dir: &Path) -> (String, String) {
    let mach_ok = dir.join("mach_ok.json");
    fs::write(
        &mach_ok,
        serde_json::to_vec_pretty(&json!({
            "type": "machine",
            "name": "TestMach",
            "from": "User",
            "printer_technology": "FFF",
            "gcode_flavor": "bogus_flavor",
            "nozzle_diameter": ["0.4"]
        }))
        .unwrap(),
    )
    .unwrap();
    let proc_bad = dir.join("proc_bad_inh.json");
    fs::write(
        &proc_bad,
        serde_json::to_vec_pretty(&json!({
            "type": "process",
            "name": "TestProcBad",
            "from": "User",
            "inherits": "NoSuchBasePreset",
            "sparse_infill_pattern": "bogus_bad_inh"
        }))
        .unwrap(),
    )
    .unwrap();
    (
        mach_ok.display().to_string(),
        proc_bad.display().to_string(),
    )
}

#[test]
fn info_with_export_3mf_emits_warnings_once() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let bytes = saved_all_three_sources();
    let presets_dir = case_dir("info-export-3mf-presets");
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
    let load_settings = format!("{};{}", presets[0], presets[1]);
    let args = args_vec(&[
        "--info",
        "--export-3mf",
        "exported.3mf",
        "--load-settings",
        &load_settings,
        "--outputdir",
        "out",
        "in.3mf",
    ]);
    let warnings = compare_info_case(
        "info-export-3mf",
        0,
        |cwd| fs::write(cwd.join("in.3mf"), &bytes).unwrap(),
        &args,
    );
    assert_eq!(warnings.len(), 8, "expected 6 3MF + 2 preset warnings once");
}

#[test]
fn info_with_export_settings_emits_warnings_once() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let bytes = saved_all_three_sources();
    let presets_dir = case_dir("info-export-settings-presets");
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
    let load_settings = format!("{};{}", presets[0], presets[1]);
    let args = args_vec(&[
        "--info",
        "--export-settings",
        "out/settings.json",
        "--load-settings",
        &load_settings,
        "--outputdir",
        "out",
        "in.3mf",
    ]);
    let warnings = compare_info_case(
        "info-export-settings",
        0,
        |cwd| fs::write(cwd.join("in.3mf"), &bytes).unwrap(),
        &args,
    );
    assert_eq!(warnings.len(), 8, "expected 6 3MF + 2 preset warnings once");
}

#[test]
fn info_with_export_stl_records_result_json_warnings() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let bytes = saved_all_three_sources();
    let warnings = compare_info_case(
        "info-export-stl",
        0,
        |cwd| fs::write(cwd.join("in.3mf"), &bytes).unwrap(),
        &args_vec(&["--info", "--export-stl", "--outputdir", "out", "in.3mf"]),
    );
    assert_eq!(
        warnings.len(),
        6,
        "expected 6 warnings in stderr and result"
    );
}

#[test]
fn info_with_export_stls_records_result_json_warnings() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let bytes = saved_all_three_sources();
    let warnings = compare_info_case(
        "info-export-stls",
        0,
        |cwd| fs::write(cwd.join("in.3mf"), &bytes).unwrap(),
        &args_vec(&[
            "--info",
            "--export-stls",
            "out/stls",
            "--outputdir",
            "out",
            "in.3mf",
        ]),
    );
    assert_eq!(
        warnings.len(),
        6,
        "expected 6 warnings in stderr and result"
    );
}

#[test]
fn info_with_slice_zero_emits_warnings_once() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let bytes = build_saved(&SavedPatch {
        project: &[("seam_position", "bogus_proj")],
        object: &[("wall_generator", "bogus_obj")],
        part: &[("sparse_infill_pattern", "bogus_part")],
        range: None,
    });
    let warnings = compare_info_case(
        "info-slice-0",
        0,
        |cwd| fs::write(cwd.join("in.3mf"), &bytes).unwrap(),
        &args_vec(&["--info", "--slice", "0", "--outputdir", "out", "in.3mf"]),
    );
    assert_eq!(
        warnings.len(),
        3,
        "expected 3 warnings once on --info --slice 0"
    );
}

#[test]
fn info_failing_preset_resolution_omits_failed_file_warnings() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let presets_dir = case_dir("stl-bad-inh-presets");
    let (mach_ok, proc_bad) = write_standalone_and_failing_presets(presets_dir.path());
    let load_settings = format!("{mach_ok};{proc_bad}");
    let args = args_vec(&[
        "--info",
        "--load-settings",
        &load_settings,
        "--outputdir",
        "out",
        "part.stl",
    ]);
    let warnings = compare_info_case(
        "stl-bad-inherits",
        251,
        |cwd| fs::write(cwd.join("part.stl"), STL_BYTES).unwrap(),
        &args,
    );
    assert_eq!(
        warnings.len(),
        1,
        "only mach_ok warning should emit: {warnings:#?}"
    );
    assert!(warnings[0].contains("mach_ok.json"));
}

#[test]
fn info_saved_3mf_failing_preset_resolution_keeps_3mf_and_earlier_preset_only() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let bytes = build_saved(&SavedPatch {
        project: &[("sparse_infill_pattern", "bogus_proj_enum")],
        ..Default::default()
    });
    let presets_dir = case_dir("saved-bad-inh-presets");
    let (mach_ok, proc_bad) = write_standalone_and_failing_presets(presets_dir.path());
    let load_settings = format!("{mach_ok};{proc_bad}");
    let args = args_vec(&[
        "--info",
        "--load-settings",
        &load_settings,
        "--outputdir",
        "out",
        "in.3mf",
    ]);
    let warnings = compare_info_case(
        "saved-bad-inherits",
        251,
        |cwd| fs::write(cwd.join("in.3mf"), &bytes).unwrap(),
        &args,
    );
    assert_eq!(
        warnings.len(),
        2,
        "only in.3mf + mach_ok warnings should emit: {warnings:#?}"
    );
    assert!(warnings[0].contains("in.3mf"));
    assert!(warnings[1].contains("mach_ok.json"));
}
