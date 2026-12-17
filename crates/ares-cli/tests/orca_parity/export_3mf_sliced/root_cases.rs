#[cfg(target_os = "linux")]
use std::{
    fs,
    path::{Path, PathBuf},
};

#[cfg(target_os = "linux")]
use super::super::direct_stl_slice::{inventory, normalized_gcode, normalized_report, square_stl};
#[cfg(target_os = "linux")]
use super::{
    SETTINGS, compare_members, compare_sliced_archives, invoke, read_members, write_inputs,
};
use super::{SavedShape, SlicedInput, sliced_archive_matches_native};
#[cfg(target_os = "linux")]
use crate::{OrcaRunner, native_wall_clock::result_comparison_bytes, runner::repo_root};

#[test]
fn cli_sliced_3mf_from_stl_matches_native_archive() {
    sliced_archive_matches_native(SlicedInput::Stl);
}

#[test]
fn cli_sliced_3mf_with_fractional_area_matches_native_plate_json() {
    sliced_archive_matches_native(SlicedInput::ChamferedStl);
}

#[test]
fn cli_sliced_3mf_from_saved_project_matches_native_archive() {
    sliced_archive_matches_native(SlicedInput::Saved(SavedShape::Single));
}

#[test]
fn cli_sliced_3mf_with_two_objects_matches_native_archive() {
    sliced_archive_matches_native(SlicedInput::Saved(SavedShape::TwoObjects));
}

// Plater::send_gcode (Plater.cpp:21240) and --min-save (OrcaSlicer.cpp:8402-8403) both add SaveStrategy::SkipModel: the print-job file a print host receives.
#[test]
fn cli_min_save_sliced_3mf_from_saved_project_matches_native_archive() {
    sliced_archive_matches_native(SlicedInput::MinSave(SavedShape::Single));
}

#[test]
fn cli_min_save_sliced_3mf_with_two_objects_matches_native_archive() {
    sliced_archive_matches_native(SlicedInput::MinSave(SavedShape::TwoObjects));
}

#[cfg(target_os = "linux")]
#[test]
fn cli_sliced_3mf_from_arranged_stls_matches_native_archive() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let native_cwd = root.join("native-arranged/cwd");
    let ares_cwd = root.join("ares-arranged/cwd");
    for dir in [&native_cwd, &ares_cwd] {
        fs::create_dir_all(dir.join("out")).unwrap();
    }
    write_inputs(&native_cwd);
    for (name, edge) in [("large.stl", 180.0), ("medium.stl", 102.0)] {
        fs::write(native_cwd.join(name), square_stl([0.0, 0.0], edge, 1.2)).unwrap();
    }
    for file in [
        "large.stl",
        "medium.stl",
        "machine.json",
        "process.json",
        "filament.json",
    ] {
        fs::copy(native_cwd.join(file), ares_cwd.join(file)).unwrap();
    }
    let argv = [
        SETTINGS.as_slice(),
        &[
            "--slice",
            "0",
            "--arrange",
            "1",
            "--export-3mf",
            "export.3mf",
            "large.stl",
            "medium.stl",
        ],
    ]
    .concat();
    assert_eq!(invoke(runner.bin(), &native_cwd, &argv), Some(0));
    let native = read_members(&native_cwd.join("export.3mf"));
    assert_eq!(native.len(), 17);
    for plate in [1, 2] {
        let gcode = format!("Metadata/plate_{plate}.gcode");
        let md5 = format!("{gcode}.md5");
        assert!(
            !native
                .iter()
                .find(|entry| entry.name == gcode)
                .unwrap()
                .bytes
                .is_empty()
        );
        assert_eq!(
            native
                .iter()
                .find(|entry| entry.name == md5)
                .unwrap()
                .bytes
                .len(),
            32
        );
    }
    let ares = Path::new(env!("CARGO_BIN_EXE_ares"));
    assert_eq!(
        invoke(ares, &ares_cwd, &argv),
        Some(0),
        "arranged STL export failed in {}",
        ares_cwd.display()
    );
    let actual = read_members(&ares_cwd.join("export.3mf"));
    let gcode_members = actual
        .iter()
        .map(|entry| entry.name.as_str())
        .filter(|name| {
            name.starts_with("Metadata/plate_")
                && (name.ends_with(".gcode.md5") || name.ends_with(".gcode"))
        })
        .collect::<Vec<_>>();
    assert_eq!(
        gcode_members,
        [
            "Metadata/plate_1.gcode.md5",
            "Metadata/plate_2.gcode.md5",
            "Metadata/plate_1.gcode",
            "Metadata/plate_2.gcode",
        ],
        "arranged STL export must write all checksums before G-code"
    );
    compare_members(native, actual);
}

#[test]
fn cli_sliced_3mf_with_translated_model_part_matches_native_archive() {
    sliced_archive_matches_native(SlicedInput::Saved(SavedShape::TwoObjectsWithParts));
}

#[cfg(target_os = "linux")]
#[test]
fn compat17_slice_one_export_matches_native() {
    let Some((root, native, ares)) = compat17_export(
        &[
            "--slice",
            "1",
            "--outputdir",
            "out",
            "--export-3mf",
            "out.3mf",
        ],
        true,
        0,
    ) else {
        return;
    };
    let native_out = native.join("out");
    let ares_out = ares.join("out");
    for out in [&native_out, &ares_out] {
        assert_eq!(
            inventory(out),
            ["out.3mf", "plate_1.gcode", "result.json"],
            "{root:?}"
        );
    }
    assert_eq!(
        normalized_gcode(&native_out.join("plate_1.gcode")),
        normalized_gcode(&ares_out.join("plate_1.gcode")),
        "{root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(native_out.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(ares_out.join("result.json")).unwrap()),
        "{root:?}"
    );
    let report = normalized_report(&native_out);
    assert_eq!(report["return_code"], 0);
    assert_eq!(report["sliced_plates"][0]["triangle_count"], 4);
    for stream in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("native").join(stream)).unwrap(),
            fs::read(root.join("ares").join(stream)).unwrap(),
            "{stream} {root:?}"
        );
    }
    compare_sliced_archives(&native_out.join("out.3mf"), &ares_out.join("out.3mf"));
}

#[cfg(target_os = "linux")]
#[test]
fn compat17_unprintable_area_retains_loose_gcode_and_report() {
    let Some((root, native, ares)) = compat17_export(
        &[
            "--slice",
            "0",
            "--arrange",
            "0",
            "--outputdir",
            "out",
            "--export-3mf",
            "out.3mf",
        ],
        true,
        154,
    ) else {
        return;
    };
    let native_out = native.join("out");
    let ares_out = ares.join("out");
    for out in [&native_out, &ares_out] {
        assert_eq!(inventory(out), ["plate_1.gcode", "result.json"], "{root:?}");
        assert!(!out.join("out.3mf").exists());
    }
    assert_eq!(
        normalized_gcode(&native_out.join("plate_1.gcode")),
        normalized_gcode(&ares_out.join("plate_1.gcode")),
        "{root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(native_out.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(ares_out.join("result.json")).unwrap()),
        "{root:?}"
    );
    let report = normalized_report(&native_out);
    assert_eq!(report["return_code"], -102);
    assert_eq!(
        report["error_string"],
        "Found G-code in unprintable area of multi-extruder printers after slicing. Please make sure the 3mf file can be successfully sliced in the latest Orca Slicer."
    );
    for stream in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("native").join(stream)).unwrap(),
            fs::read(root.join("ares").join(stream)).unwrap(),
            "{stream} {root:?}"
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn no_preset_validation_failure_writes_outputdir_report() {
    let Some((root, native, ares)) = compat17_export(
        &[
            "--slice",
            "1",
            "--outputdir",
            "out",
            "--export-3mf",
            "out.3mf",
        ],
        false,
        205,
    ) else {
        return;
    };
    let native_out = native.join("out");
    let ares_out = ares.join("out");
    for out in [&native_out, &ares_out] {
        assert_eq!(inventory(out), ["result.json"], "{root:?}");
        assert!(!out.join("out.3mf").exists());
        assert!(!out.join("plate_1.gcode").exists());
    }
    assert_eq!(
        result_comparison_bytes(&fs::read(native_out.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(ares_out.join("result.json")).unwrap()),
        "{root:?}"
    );
    let report = normalized_report(&native_out);
    assert_eq!(report["return_code"], -51);
    assert_eq!(report["sparse_infill_density"], 20.0);
    assert_eq!(
        report["error_string"],
        "There are some incorrect slicing parameters in the 3mf. Please verify the slicing of all plates in Orca Slicer before uploading."
    );
    for stream in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("native").join(stream)).unwrap(),
            fs::read(root.join("ares").join(stream)).unwrap(),
            "{stream} {root:?}"
        );
    }
}

#[cfg(target_os = "linux")]
fn compat17_export(
    actions: &[&str],
    presets: bool,
    expected: i32,
) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let root = runner.work_dir().to_path_buf();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    let clean = repo_root().join("tests/parity/stl-exact-repeated-corners/clean.stl");
    for dir in [&native, &ares] {
        fs::create_dir_all(dir.join("out")).unwrap();
        fs::copy(&clean, dir.join("clean.stl")).unwrap();
    }
    let compat = repo_root().join("tests/parity/validation/cli-exit/compat17");
    let settings = format!(
        "{};{}",
        compat.join("machine-same-name.json").display(),
        compat.join("process-compatible-including.json").display()
    );
    let filament = compat.join("filament-generic-pla.json");
    let filament = filament.to_str().unwrap();
    let mut argv = Vec::new();
    if presets {
        argv.extend([
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament,
        ]);
    }
    argv.extend_from_slice(actions);
    argv.push("clean.stl");
    assert_eq!(
        invoke(runner.bin(), &native, &argv),
        Some(expected),
        "Native at {root:?}"
    );
    assert_eq!(
        invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &argv),
        Some(expected),
        "Ares at {root:?}"
    );
    Some((root, native, ares))
}
