use std::{fs, path::Path};

use super::super::direct_stl_slice::{inventory, normalized_gcode, normalized_report};
use super::{GCODE, OrcaRunner, SETTINGS, STL, compare_sliced_archives, invoke, read_members};

const ARCHIVE: &str = "export.3mf";
const LOOSE_GCODE: &str = "plate_1.gcode";
const MIN_SAVE_MEMBERS: &[&str] = &[
    "[Content_Types].xml",
    "Metadata/plate_1.json",
    "3D/3dmodel.model",
    "Metadata/project_settings.config",
    "Metadata/plate_1.gcode.md5",
    GCODE,
    "Metadata/_rels/model_settings.config.rels",
    "Metadata/model_settings.config",
    "Metadata/slice_info.config",
    "Metadata/filament_sequence.json",
    "_rels/.rels",
];

#[test]
fn export_before_slice_publishes_archive_and_loose_gcode() {
    compare(&["--export-3mf", ARCHIVE, "--slice", "0"], true, true);
}

#[test]
fn export_after_slice_publishes_archive_and_loose_gcode() {
    compare(&["--slice", "0", "--export-3mf", ARCHIVE], true, true);
}

#[test]
fn min_save_export_before_slice_publishes_minimum_archive_and_loose_gcode() {
    compare(
        &["--min-save", "--export-3mf", ARCHIVE, "--slice", "0"],
        true,
        true,
    );
}

#[test]
fn min_save_export_after_slice_publishes_minimum_archive_and_loose_gcode() {
    compare(
        &["--slice", "0", "--export-3mf", ARCHIVE, "--min-save"],
        true,
        true,
    );
}

#[test]
fn archive_only_reports_the_all_plates_selector() {
    compare(&["--slice", "0", "--export-3mf", ARCHIVE], false, true);
}

#[test]
fn slice_without_archive_publishes_loose_gcode() {
    compare(&["--slice", "0"], true, false);
}

#[test]
fn plain_sliced_project_with_orientation_matches_native() {
    compare_plain("1");
}

#[test]
fn plain_sliced_project_without_orientation_matches_native() {
    compare_plain("0");
}

fn compare_plain(orient: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    let prism = super::super::cli_orient_3mf_slice::prism_3mf();
    for dir in [&native, &ares] {
        fs::create_dir_all(dir.join("out")).unwrap();
        fs::write(dir.join("model.3mf"), &prism).unwrap();
    }
    super::super::export_stl::write_native_presets(&native);
    for name in ["machine.json", "process.json", "filament.json"] {
        fs::copy(native.join(name), ares.join(name)).unwrap();
    }
    let mut args = vec!["--orient", orient];
    args.extend(SETTINGS);
    args.extend([
        "--slice",
        "0",
        "--outputdir",
        "out",
        "--export-3mf",
        ARCHIVE,
        "model.3mf",
    ]);
    assert_eq!(
        invoke(runner.bin(), &native, &args),
        Some(0),
        "Native at {root:?}"
    );
    let exit = invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &args);
    assert_eq!(exit, Some(0), "Ares at {root:?}");
    compare_outputs(root, &native, &ares, true, true);
}

fn compare(actions: &[&str], outputdir: bool, archive: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for dir in [&native, &ares] {
        fs::create_dir_all(dir.join("out")).unwrap();
    }
    super::write_inputs(&native);
    for name in [STL, "machine.json", "process.json", "filament.json"] {
        fs::copy(native.join(name), ares.join(name)).unwrap();
    }
    let mut argv = [SETTINGS.as_slice(), actions].concat();
    if outputdir {
        argv.extend(["--outputdir", "out"]);
    }
    argv.push(STL);
    let native_exit = invoke(runner.bin(), &native, &argv);
    assert_eq!(native_exit, Some(0), "Native at {}", root.display());
    if actions.contains(&"--min-save") {
        let members = read_members(&native.join("out").join(ARCHIVE));
        let names: Vec<_> = members.iter().map(|member| member.name.as_str()).collect();
        assert_eq!(names, MIN_SAVE_MEMBERS, "{}", root.display());
    }
    let ares_exit = invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &argv);
    assert_eq!(ares_exit, native_exit, "Ares at {}", root.display());

    compare_outputs(root, &native, &ares, outputdir, archive);
}

fn compare_outputs(root: &Path, native: &Path, ares: &Path, outputdir: bool, archive: bool) {
    let native_out = native.join(if outputdir { "out" } else { "" });
    let ares_out = ares.join(if outputdir { "out" } else { "" });
    for cwd in [native, ares] {
        assert!(!cwd.join(LOOSE_GCODE).exists());
        if !outputdir {
            assert!(inventory(&cwd.join("out")).is_empty());
        }
    }
    if outputdir {
        let expected: &[&str] = if archive {
            &[ARCHIVE, LOOSE_GCODE, "result.json"]
        } else {
            &[LOOSE_GCODE, "result.json"]
        };
        assert_eq!(inventory(&native_out), expected);
        assert_eq!(inventory(&ares_out), expected);
        assert!(
            normalized_gcode(&native_out.join(LOOSE_GCODE))
                == normalized_gcode(&ares_out.join(LOOSE_GCODE)),
            "whole loose G-code differs at {}",
            root.display()
        );
    }
    let report = normalized_report(&native_out);
    assert_eq!(report["plate_index"], 0);
    assert_eq!(report["sliced_plates"][0]["id"], 1);
    assert_eq!(normalized_report(&ares_out), report, "{}", root.display());
    if archive {
        compare_sliced_archives(&native_out.join(ARCHIVE), &ares_out.join(ARCHIVE));
        if outputdir {
            for out in [&native_out, &ares_out] {
                let bytes = fs::read(out.join(LOOSE_GCODE)).unwrap();
                let members = read_members(&out.join(ARCHIVE));
                let embedded = members.iter().find(|member| member.name == GCODE).unwrap();
                assert!(embedded.bytes == bytes, "archive G-code differs at {out:?}");
            }
        }
    }
}
