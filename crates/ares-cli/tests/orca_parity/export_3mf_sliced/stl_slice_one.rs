use std::{fs, path::Path};

use super::super::direct_stl_slice::{inventory, normalized_gcode, normalized_report};
use super::{GCODE, OrcaRunner, SETTINGS, STL, compare_sliced_archives, invoke, read_members};
use crate::{native_wall_clock::result_comparison_bytes, runner::repo_root};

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
fn slice_one_export_before_slice_publishes_archive_and_loose_gcode() {
    direct_stl(&["--export-3mf", ARCHIVE, "--slice", "1"], true, true, 1);
}

#[test]
fn slice_one_export_after_slice_publishes_archive_and_loose_gcode() {
    direct_stl(&["--slice", "1", "--export-3mf", ARCHIVE], true, true, 1);
}

#[test]
fn min_save_slice_one_export_publishes_minimum_archive_and_loose_gcode() {
    direct_stl(
        &["--min-save", "--export-3mf", ARCHIVE, "--slice", "1"],
        true,
        true,
        1,
    );
}

#[test]
fn slice_one_archive_only_reports_plate_one_selector() {
    direct_stl(&["--slice", "1", "--export-3mf", ARCHIVE], false, true, 1);
}

#[test]
fn slice_one_empty_volume_with_outputdir_matches_native() {
    empty_volume(true);
}

#[test]
fn slice_one_empty_volume_without_outputdir_matches_native() {
    empty_volume(false);
}

fn direct_stl(actions: &[&str], outputdir: bool, archive: bool, selector: u32) {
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
    assert_eq!(
        invoke(runner.bin(), &native, &argv),
        Some(0),
        "Native at {}",
        root.display()
    );
    if actions.contains(&"--min-save") {
        let members = read_members(&native.join("out").join(ARCHIVE));
        let names: Vec<_> = members.iter().map(|member| member.name.as_str()).collect();
        assert_eq!(names, MIN_SAVE_MEMBERS, "{}", root.display());
    }
    let ares_exit = invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &argv);
    assert_eq!(ares_exit, Some(0), "Ares at {}", root.display());
    compare_outputs(root, &native, &ares, (outputdir, archive), selector);
}

fn compare_outputs(
    root: &Path,
    native: &Path,
    ares: &Path,
    (outputdir, archive): (bool, bool),
    selector: u32,
) {
    let native_out = native.join(if outputdir { "out" } else { "" });
    let ares_out = ares.join(if outputdir { "out" } else { "" });
    for cwd in [native, ares] {
        assert!(!cwd.join(LOOSE_GCODE).exists());
        if !outputdir {
            assert!(fs::read_dir(cwd.join("out")).unwrap().next().is_none());
        }
    }
    if outputdir {
        let expected: &[&str] = if archive {
            &[ARCHIVE, LOOSE_GCODE, "result.json"]
        } else {
            &[LOOSE_GCODE, "result.json"]
        };
        let inventory = |dir: &Path| {
            let mut files = fs::read_dir(dir)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect::<Vec<_>>();
            files.sort_unstable();
            files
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
    assert_eq!(report["plate_index"], selector);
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

fn empty_volume(outputdir: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for dir in [&native, &ares] {
        fs::create_dir_all(dir).unwrap();
        if outputdir {
            fs::create_dir(dir.join("out")).unwrap();
        }
        fs::copy(
            repo_root().join("tests/parity/inspect-paint-tiny/tiny-cube.stl"),
            dir.join("tiny-cube.stl"),
        )
        .unwrap();
    }
    let profiles = repo_root().join("OrcaSlicer/resources/profiles/Snapmaker");
    let machine = profiles.join("machine/Snapmaker U1 (0.4 nozzle).json");
    let process = profiles.join("process/0.20 Standard @Snapmaker U1 (0.4 nozzle).json");
    let filament = profiles.join("filament/Generic PETG @U1 0.4 nozzle.json");
    let settings = format!("{};{}", machine.display(), process.display());
    let mut argv = vec![
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.to_str().unwrap(),
        "--slice",
        "1",
    ];
    if outputdir {
        argv.extend(["--outputdir", "out"]);
    }
    argv.extend(["--export-3mf", "model.3mf", "tiny-cube.stl"]);
    let native_exit = invoke(runner.bin(), &native, &argv);
    assert_eq!(native_exit, Some(206), "Native at {}", root.display());
    let ares_exit = invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &argv);
    assert_eq!(ares_exit, Some(206), "Ares at {}", root.display());
    for stream in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("native").join(stream)).unwrap(),
            fs::read(root.join("ares").join(stream)).unwrap(),
            "{stream} differs at {}",
            root.display()
        );
    }
    let report = if outputdir {
        "out/result.json"
    } else {
        "result.json"
    };
    assert_eq!(
        result_comparison_bytes(&fs::read(native.join(report)).unwrap()),
        result_comparison_bytes(&fs::read(ares.join(report)).unwrap()),
        "failure report differs at {}",
        root.display()
    );
    let products = |dir: &Path| {
        let out = if outputdir {
            dir.join("out")
        } else {
            dir.to_path_buf()
        };
        let mut files = fs::read_dir(&out)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name != "00000.log")
            .collect::<Vec<_>>();
        files.sort_unstable();
        files
    };
    let expected: &[&str] = if outputdir {
        &["result.json"]
    } else {
        &["result.json", "tiny-cube.stl"]
    };
    assert_eq!(products(&native), expected);
    assert_eq!(products(&ares), expected);
    for dir in [&native, &ares] {
        let out = if outputdir {
            dir.join("out")
        } else {
            dir.to_path_buf()
        };
        assert!(!out.join("model.3mf").exists());
        assert!(!out.join(LOOSE_GCODE).exists());
    }
}

#[test]
fn arranged_multi_stl_outputdir_matches_native() {
    arranged_multi_stl(true);
}

#[test]
fn arranged_multi_stl_without_outputdir_matches_native() {
    arranged_multi_stl(false);
}

fn arranged_multi_stl(outputdir: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    let fixtures = repo_root().join("tests/parity/stl-exact-repeated-corners");
    for dir in [&native, &ares] {
        fs::create_dir_all(dir).unwrap();
        for name in ["clean.stl", "repeat-tail.stl"] {
            fs::copy(fixtures.join(name), dir.join(name)).unwrap();
        }
        if outputdir {
            fs::create_dir(dir.join("out")).unwrap();
        }
    }
    let compat = repo_root().join("tests/parity/validation/cli-exit/compat17");
    let settings = format!(
        "{};{}",
        compat.join("machine-same-name.json").display(),
        compat.join("process-compatible-including.json").display()
    );
    let filament = compat.join("filament-generic-pla.json");
    let mut argv = vec![
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.to_str().unwrap(),
        "--slice",
        "0",
        "--arrange",
        "1",
    ];
    if outputdir {
        argv.extend(["--outputdir", "out"]);
    }
    argv.extend(["--export-3mf", ARCHIVE, "clean.stl", "repeat-tail.stl"]);
    assert_eq!(
        invoke(runner.bin(), &native, &argv),
        Some(0),
        "Native at {root:?}"
    );
    assert_eq!(
        invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &argv),
        Some(0),
        "Ares at {root:?}"
    );
    let native_out = if outputdir {
        native.join("out")
    } else {
        native.clone()
    };
    let ares_out = if outputdir {
        ares.join("out")
    } else {
        ares.clone()
    };
    if outputdir {
        for out in [&native_out, &ares_out] {
            assert_eq!(
                inventory(out),
                [ARCHIVE, LOOSE_GCODE, "result.json"],
                "{root:?}"
            );
            let bytes = fs::read(out.join(LOOSE_GCODE)).unwrap();
            let members = read_members(&out.join(ARCHIVE));
            let embedded = members.iter().find(|member| member.name == GCODE).unwrap();
            assert!(embedded.bytes == bytes, "archive G-code differs at {out:?}");
        }
        assert_eq!(
            normalized_gcode(&native_out.join(LOOSE_GCODE)),
            normalized_gcode(&ares_out.join(LOOSE_GCODE)),
            "{root:?}"
        );
    } else {
        for dir in [&native, &ares] {
            assert!(dir.join(ARCHIVE).exists());
            assert!(dir.join("result.json").exists());
            assert!(!dir.join(LOOSE_GCODE).exists());
        }
    }
    assert_eq!(
        result_comparison_bytes(&fs::read(native_out.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(ares_out.join("result.json")).unwrap()),
        "{root:?}"
    );
    let report = normalized_report(&native_out);
    assert_eq!(report["return_code"], 0);
    assert_eq!(report["plate_index"], 0);
    assert_eq!(report["layer_height"], 0.20000000298023224);
    assert_eq!(report["wall_loops"], 2);
    assert_eq!(report["sparse_infill_density"], 15.0);
    assert_eq!(report["sliced_plates"][0]["id"], 1);
    assert_eq!(report["sliced_plates"][0]["triangle_count"], 8);
    for stream in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("native").join(stream)).unwrap(),
            fs::read(root.join("ares").join(stream)).unwrap(),
            "{stream} {root:?}"
        );
    }
    compare_sliced_archives(&native_out.join(ARCHIVE), &ares_out.join(ARCHIVE));
}
