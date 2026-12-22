use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use super::normalized_gcode;
use crate::{
    artifacts, case_support::fifo_case, native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/custom-gcode-overview/two-plates.3mf");
const CUBE: &[u8] = include_bytes!("../../../../../tests/parity/cube10.stl");

fn preset_paths() -> (String, String) {
    let profiles = crate::runner::repo_root().join("OrcaSlicer/resources/profiles/BBL");
    let machine = profiles.join("machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let process = profiles.join("process/0.20mm Standard @BBL X1C.json");
    let filament = profiles.join("filament/Bambu PLA Basic @BBL X1C.json");
    (
        format!("{};{}", machine.display(), process.display()),
        filament.display().to_string(),
    )
}

fn root(name: &str) -> PathBuf {
    tempfile::Builder::new()
        .prefix(&format!("route-progress-{name}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn file(root: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = root.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn saved_project_non_slicing_routes_pipe_progress() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root("saved");
    let project = file(&root, "project.3mf", PROJECT);
    for (name, args, exit) in [
        ("p_info", vec!["--info".to_owned()], 0),
        (
            "p_export3mf",
            vec!["--export-3mf".to_owned(), "out.3mf".to_owned()],
            0,
        ),
        (
            "p_export_settings",
            vec!["--export-settings".to_owned(), "settings.json".to_owned()],
            0,
        ),
        (
            "p_export_settings_stdout",
            vec!["--export-settings".to_owned(), "-".to_owned()],
            0,
        ),
        ("p_inspect_mesh", vec!["--inspect-mesh".to_owned()], 0),
        ("p_inspect_paint", vec!["--inspect-paint".to_owned()], 0),
        ("p_export_stl", vec!["--export-stl".to_owned()], 0),
        (
            "p_slice1_info",
            vec![
                "--slice".to_owned(),
                "1".to_owned(),
                "--outputdir".to_owned(),
                "out".to_owned(),
                "--info".to_owned(),
            ],
            0,
        ),
        (
            "p_slice1_export3mf",
            vec![
                "--slice".to_owned(),
                "1".to_owned(),
                "--outputdir".to_owned(),
                "out".to_owned(),
                "--export-3mf".to_owned(),
                "out.3mf".to_owned(),
            ],
            0,
        ),
        (
            "p_slice1_export_settings",
            vec![
                "--slice".to_owned(),
                "1".to_owned(),
                "--outputdir".to_owned(),
                "out".to_owned(),
                "--export-settings".to_owned(),
                "settings.json".to_owned(),
            ],
            0,
        ),
    ] {
        check(&runner, &root, (name, &project, &args, exit));
    }
}

#[test]
fn direct_stl_non_slicing_routes_pipe_progress() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root("direct-actions");
    let input = file(&root, "model.stl", CUBE);
    for (name, args, exit) in [
        (
            "s_export3mf",
            vec!["--export-3mf".to_owned(), "out.3mf".to_owned()],
            0,
        ),
        (
            "s_export_settings",
            vec!["--export-settings".to_owned(), "settings.json".to_owned()],
            0,
        ),
        ("s_info", vec!["--info".to_owned()], 0),
        ("s_inspect_mesh", vec!["--inspect-mesh".to_owned()], 0),
        ("s_inspect_paint", vec!["--inspect-paint".to_owned()], 0),
        ("s_export_stl", vec!["--export-stl".to_owned()], 0),
        (
            "s_export_stls",
            vec!["--export-stls".to_owned(), "stls".to_owned()],
            0,
        ),
    ] {
        check(&runner, &root, (name, &input, &args, exit));
    }
}

#[test]
fn direct_stl_slice_routes_pipe_progress() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root("direct-slice");
    let input = file(&root, "model.stl", CUBE);
    let (settings, filament) = preset_paths();
    let presets = vec![
        "--load-settings".to_owned(),
        settings.clone(),
        "--load-filaments".to_owned(),
        filament.clone(),
    ];
    let mut cases: Vec<(String, Vec<String>, i32)> = vec![
        (
            "s_default_slice1".to_owned(),
            vec![
                "--slice".to_owned(),
                "1".to_owned(),
                "--outputdir".to_owned(),
                "out".to_owned(),
            ],
            205,
        ),
        (
            "s_default_slice0".to_owned(),
            vec![
                "--slice".to_owned(),
                "0".to_owned(),
                "--outputdir".to_owned(),
                "out".to_owned(),
            ],
            205,
        ),
        (
            "s_strict_slice1_default".to_owned(),
            vec![
                "--strict".to_owned(),
                "--slice".to_owned(),
                "1".to_owned(),
                "--outputdir".to_owned(),
                "out".to_owned(),
            ],
            205,
        ),
        (
            "s_mtcpp_slice1".to_owned(),
            vec![
                "--mtcpp".to_owned(),
                "100".to_owned(),
                "--slice".to_owned(),
                "1".to_owned(),
                "--outputdir".to_owned(),
                "out".to_owned(),
            ],
            205,
        ),
        (
            "s_repair_slice1".to_owned(),
            vec![
                "--repair".to_owned(),
                "--slice".to_owned(),
                "1".to_owned(),
                "--outputdir".to_owned(),
                "out".to_owned(),
            ],
            205,
        ),
        (
            "s_orient_slice1".to_owned(),
            vec![
                "--orient".to_owned(),
                "1".to_owned(),
                "--slice".to_owned(),
                "1".to_owned(),
                "--outputdir".to_owned(),
                "out".to_owned(),
            ],
            205,
        ),
        (
            "s_settings_only_slice1".to_owned(),
            ["--slice", "1", "--outputdir", "out", "--load-settings"]
                .iter()
                .map(|value| (*value).to_owned())
                .chain([settings.clone()])
                .collect(),
            0,
        ),
        (
            "s_filaments_only_slice1".to_owned(),
            ["--slice", "1", "--outputdir", "out", "--load-filaments"]
                .iter()
                .map(|value| (*value).to_owned())
                .chain([filament.clone()])
                .collect(),
            205,
        ),
    ];
    let mut presets_slice1 = vec!["--slice", "1", "--outputdir", "out"];
    presets_slice1.extend(presets.iter().map(String::as_str));
    cases.push(("s_presets_slice1".to_owned(), join(presets_slice1), 0));
    let mut presets_slice0 = vec!["--slice", "0", "--outputdir", "out"];
    presets_slice0.extend(presets.iter().map(String::as_str));
    cases.push(("s_presets_slice0".to_owned(), join(presets_slice0), 0));
    for (name, args, exit) in cases {
        check(&runner, &root, (&name, &input, &args, exit));
    }
    let other = file(&root, "second.stl", CUBE);
    let mut args = vec![
        "--slice".to_owned(),
        "0".to_owned(),
        "--arrange".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ];
    args.extend(presets);
    args.push(other.display().to_string());
    check(&runner, &root, ("s_two_presets_slice0", &input, &args, 206));
}

fn join(args: Vec<&str>) -> Vec<String> {
    args.into_iter().map(str::to_owned).collect()
}

fn check(
    runner: &OrcaRunner,
    root: &Path,
    (name, project, args, expected_exit): (&str, &Path, &[String], i32),
) {
    let argv = args.iter().map(String::as_str).collect::<Vec<_>>();
    let ares_bin = Path::new(env!("CARGO_BIN_EXE_ares"));
    let cwd = |label: &str| root.join(format!("{name}-{label}"));
    let native_control = cwd("native-control");
    let native = cwd("native-pipe");
    let ares_control = cwd("ares-control");
    let ares = cwd("ares-pipe");
    fifo_case::run(
        runner.bin(),
        &native_control,
        project,
        &argv,
        (false, expected_exit),
    );
    let native_records =
        fifo_case::run(runner.bin(), &native, project, &argv, (true, expected_exit));
    fifo_case::run(
        ares_bin,
        &ares_control,
        project,
        &argv,
        (false, expected_exit),
    );
    let ares_records = fifo_case::run(ares_bin, &ares, project, &argv, (true, expected_exit));
    compare_same_engine(&native_control, &native, name);
    compare_same_engine(&ares_control, &ares, name);
    assert!(
        !native_records.is_empty(),
        "{name}: Native emitted no records"
    );
    assert_eq!(
        ares_records.last(),
        native_records.last(),
        "{name}: final record differs"
    );
    let mut remaining = ares_records.iter();
    for record in &native_records {
        assert!(
            remaining.any(|candidate| fifo_case::record_matches(record, candidate)),
            "{name}: missing ordered record {record}"
        );
    }
}

fn compare_same_engine(control: &Path, piped: &Path, name: &str) {
    for stream in ["stdout", "stderr"] {
        assert_eq!(
            fs::read(control.join(stream)).unwrap(),
            fs::read(piped.join(stream)).unwrap(),
            "{name}: {stream} differs"
        );
    }
    let expected = products(control);
    let actual = products(piped);
    assert_eq!(
        expected.keys().collect::<Vec<_>>(),
        actual.keys().collect::<Vec<_>>(),
        "{name}: output inventory differs"
    );
    for (path, bytes) in expected {
        let other = &actual[&path];
        if path.ends_with("result.json") {
            assert_eq!(
                result_comparison_bytes(&bytes),
                result_comparison_bytes(other),
                "{name}: {path} differs"
            );
        } else if path.ends_with(".gcode") {
            assert_eq!(
                normalized_gcode(&control.join(&path)),
                normalized_gcode(&piped.join(&path)),
                "{name}: {path} differs"
            );
        } else if !path.ends_with(".3mf") && !path.ends_with(".stl") {
            assert_eq!(&bytes, other, "{name}: {path} differs");
        }
    }
}

fn products(cwd: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    collect(cwd, cwd, &mut files);
    files
}

fn collect(root: &Path, directory: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let relative = path.strip_prefix(root).unwrap();
        let first = relative.components().next().unwrap().as_os_str();
        if matches!(
            first.to_str(),
            Some(
                "exit"
                    | "stdout"
                    | "stderr"
                    | "argv"
                    | "app"
                    | "progress.fifo"
                    | "progress.ndjson"
                    | "reader-exit"
            )
        ) {
            continue;
        }
        if path.is_dir() {
            collect(root, &path, files);
        } else {
            files.insert(
                relative.to_string_lossy().into_owned(),
                fs::read(&path).unwrap(),
            );
        }
    }
}
