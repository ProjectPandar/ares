use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use crate::{
    OrcaRunner, case_support::export_3mf_sliced::invoke,
    golden::compare_ordered_bytes_generator_only, native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

const MK4: &str = "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf";
const X1C: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";
const TWO_PLATES: &str = "tests/parity/custom-gcode-overview/two-plates.3mf";

#[test]
fn saved_mk4_slice_export_settings_matches_native() {
    compare_slice(MK4, "1", true, &[]);
}

#[test]
fn saved_mk4_slice_export_settings_with_wall_loops_matches_native() {
    compare_slice(MK4, "1", true, &["--wall-loops", "2"]);
}

#[test]
fn saved_mk4_slice_export_settings_with_printer_override_matches_native() {
    compare_slice(MK4, "1", true, &["--printer-settings-id", "census"]);
}

#[test]
fn saved_x1c_slice_export_settings_matches_native() {
    compare_slice(X1C, "1", true, &[]);
}

#[test]
fn saved_mk4_slice_zero_export_settings_matches_native() {
    compare_slice(MK4, "0", true, &[]);
}

#[test]
fn saved_two_plates_slice_two_export_settings_matches_native() {
    compare_slice(TWO_PLATES, "2", true, &[]);
}

#[test]
fn saved_mk4_export_settings_before_slice_matches_native() {
    compare_case(
        MK4,
        &[
            "--export-settings",
            "settings.json",
            "--slice",
            "1",
            "--outputdir",
            "out",
            "saved.3mf",
        ],
        0,
        true,
    );
}

#[test]
fn saved_mk4_slice_export_settings_without_outputdir_matches_native() {
    compare_slice(MK4, "1", false, &[]);
}

#[test]
fn saved_mk4_slice_export_settings_without_outputdir_with_override_matches_native() {
    compare_slice(MK4, "1", false, &["--printer-settings-id", "census"]);
}

#[test]
fn saved_mk4_slice_zero_export_settings_without_outputdir_matches_native() {
    compare_slice(MK4, "0", false, &[]);
}

#[test]
fn saved_mk4_uptodate_slice_export_settings_matches_native() {
    compare_slice(MK4, "1", true, &["--uptodate", "--wall-loops", "2"]);
}

#[test]
fn saved_mk4_export_settings_without_slice_matches_native() {
    compare_case(
        MK4,
        &["--export-settings", "settings.json", "saved.3mf"],
        0,
        false,
    );
}

#[test]
fn saved_mk4_slice_without_export_settings_matches_native() {
    compare_case(
        MK4,
        &["--slice", "1", "--outputdir", "out", "saved.3mf"],
        0,
        true,
    );
}

#[test]
fn saved_mk4_slice_export_settings_stdout_conflict_matches_native() {
    compare_case(
        MK4,
        &[
            "--slice",
            "1",
            "--outputdir",
            "out",
            "--export-settings",
            "-",
            "saved.3mf",
        ],
        254,
        true,
    );
}

#[test]
fn saved_mk4_slice_export_settings_stdout_conflict_without_outputdir_matches_native() {
    compare_case(
        MK4,
        &["--slice", "1", "--export-settings", "-", "saved.3mf"],
        254,
        false,
    );
}

#[test]
fn saved_mk4_export_settings_before_slice_error_keeps_settings_matches_native() {
    compare_case(
        MK4,
        &[
            "--export-settings",
            "settings.json",
            "--mtcpp",
            "11",
            "--slice",
            "1",
            "--outputdir",
            "out",
            "saved.3mf",
        ],
        197,
        true,
    );
}

#[test]
fn saved_mk4_export_settings_after_slice_error_omits_settings_matches_native() {
    compare_case(
        MK4,
        &[
            "--mtcpp",
            "11",
            "--slice",
            "1",
            "--outputdir",
            "out",
            "--export-settings",
            "settings.json",
            "saved.3mf",
        ],
        197,
        true,
    );
}

fn compare_slice(fixture: &str, selector: &str, outputdir: bool, flags: &[&str]) {
    let mut argv = vec!["--slice", selector];
    if outputdir {
        argv.extend(["--outputdir", "out"]);
    }
    argv.extend_from_slice(flags);
    argv.extend(["--export-settings", "settings.json", "saved.3mf"]);
    compare_case(fixture, &argv, 0, outputdir);
}

pub(super) fn compare_case(fixture: &str, argv: &[&str], exit: i32, outputdir: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("source/cwd");
    fs::create_dir_all(&source).unwrap();
    fs::copy(repo_root().join(fixture), source.join("input.3mf")).unwrap();
    assert_eq!(
        invoke(
            runner.bin(),
            &source,
            &["--debug", "0", "--export-3mf", "saved.3mf", "input.3mf"],
        ),
        Some(0),
        "Native resave at {source:?}"
    );
    let saved = fs::read(source.join("saved.3mf")).unwrap();

    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for cwd in [&native, &ares] {
        fs::create_dir_all(cwd).unwrap();
        if outputdir {
            fs::create_dir(cwd.join("out")).unwrap();
        }
        fs::write(cwd.join("saved.3mf"), &saved).unwrap();
    }
    let native_exit = invoke(runner.bin(), &native, argv);
    let ares_exit = invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, argv);
    let native_stderr = fs::read_to_string(root.join("native/stderr.log")).unwrap();
    let ares_stderr = fs::read_to_string(root.join("ares/stderr.log")).unwrap();
    assert_eq!(
        native_exit,
        Some(exit),
        "Native at {root:?}: {native_stderr}"
    );
    assert_eq!(
        ares_exit, native_exit,
        "Ares exit at {root:?}: {ares_stderr}"
    );

    for name in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("native").join(name)).unwrap(),
            fs::read(root.join("ares").join(name)).unwrap(),
            "{name} at {root:?}"
        );
    }
    assert_eq!(
        recursive_paths(&native),
        recursive_paths(&ares),
        "artifact paths at {root:?}"
    );
    for relative in ["result.json", "out/result.json"] {
        let native_report = native.join(relative);
        let ares_report = ares.join(relative);
        if native_report.exists() || ares_report.exists() {
            assert_eq!(
                result_comparison_bytes(&fs::read(&native_report).unwrap()),
                result_comparison_bytes(&fs::read(&ares_report).unwrap()),
                "{relative} at {root:?}"
            );
        }
    }
    assert_eq!(
        fs::read(native.join("settings.json")).ok(),
        fs::read(ares.join("settings.json")).ok(),
        "settings.json at {root:?}"
    );
    for gcode in gcode_paths(&native) {
        compare_ordered_bytes_generator_only(
            &fs::read(native.join(&gcode)).unwrap(),
            &fs::read(ares.join(&gcode)).unwrap(),
        )
        .unwrap_or_else(|error| panic!("{gcode:?} at {root:?}: {error}"));
    }
    for path in recursive_paths(&native) {
        if path.extension().is_some_and(|ext| ext == "3mf") && path != Path::new("saved.3mf") {
            let native_archive = native.join(&path);
            let ares_archive = ares.join(&path);
            if crate::case_support::export_3mf::archive_members(&native_archive)
                .iter()
                .any(|(name, _)| name.ends_with(".gcode"))
            {
                crate::case_support::export_3mf_sliced::compare_sliced_archives(
                    &native_archive,
                    &ares_archive,
                );
            } else {
                crate::case_support::export_3mf::compare_archive_members(
                    &crate::case_support::export_3mf::archive_members(&native_archive),
                    &crate::case_support::export_3mf::archive_members(&ares_archive),
                    &path,
                );
            }
        }
    }
    assert_eq!(
        fs::read(native.join("00000.log")).ok(),
        fs::read(ares.join("00000.log")).ok(),
        "00000.log at {root:?}"
    );
}

fn recursive_paths(root: &Path) -> BTreeSet<PathBuf> {
    fn visit(root: &Path, directory: &Path, paths: &mut BTreeSet<PathBuf>) {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            paths.insert(path.strip_prefix(root).unwrap().to_owned());
            if path.is_dir() {
                visit(root, &path, paths);
            }
        }
    }
    let mut paths = BTreeSet::new();
    visit(root, root, &mut paths);
    paths
}

fn gcode_paths(root: &Path) -> Vec<PathBuf> {
    recursive_paths(root)
        .into_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "gcode"))
        .collect()
}
