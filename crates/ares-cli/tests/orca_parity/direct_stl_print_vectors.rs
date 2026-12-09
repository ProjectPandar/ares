use super::direct_stl_repeated_load_filaments::write_distinct_filaments;
use super::{
    OrcaRunner, OsString, Path, fixture_arguments, fixture_inputs, fs, inventory, run, slice,
};

#[test]
fn float_vector_range_error_matches_native_setup_failure() {
    rejects_at_setup(
        &["--filament-max-volumetric-speed=-1"],
        &["filament_max_volumetric_speed: -1 not in range [0, 3.40282e+38]"],
    );
}

#[test]
fn repeated_nullable_int_vector_range_error_matches_native_setup_failure() {
    rejects_at_setup(
        &["--filament-flush-temp=nil", "--filament-flush-temp=205"],
        &["filament_flush_temp: nil,205 not in range [0, 1500]"],
    );
}

#[test]
fn combined_range_errors_match_native_in_key_order() {
    rejects_at_setup(
        &[
            "--nozzle-temperature=-1,220",
            "--filament-max-volumetric-speed=-1",
        ],
        &[
            "filament_max_volumetric_speed: -1 not in range [0, 3.40282e+38]",
            "nozzle_temperature: -1,220 not in range [0, 1500]",
        ],
    );
}

#[test]
fn recognized_but_disallowed_enum_matches_native_setup_failure() {
    rejects_at_setup(
        &["--gcode-flavor=makerware"],
        &["gcode_flavor: invalid value makerware"],
    );
}

pub(super) fn rejects_at_setup(options: &[&str], diagnostics: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("setup rejection requires Native OrcaSlicer");
        return;
    };
    let root = runner.work_dir();
    let argv = fixture_arguments(root, "0")(options);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run(runner.bin(), root, "native", &argv);
    let expected_exit = Some(if cfg!(unix) { 254 } else { -2 });
    assert_eq!(native.status.code(), expected_exit, "Native at {root:?}");
    let stderr = format!(
        "Params in command line error: \n{}\nsetup params error\n",
        diagnostics.join("\n")
    );
    assert_eq!(
        String::from_utf8_lossy(&native.stderr).replace("\r\n", "\n"),
        stderr,
        "Native at {root:?}"
    );
    assert!(
        inventory(&root.join("native/cwd/out")).is_empty(),
        "Native at {root:?}"
    );

    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert_eq!(ares.status.code(), native.status.code(), "Ares at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr at {root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout at {root:?}");
    assert!(
        inventory(&root.join("ares/cwd/out")).is_empty(),
        "Ares at {root:?}"
    );
}

pub(super) fn compare(actions: &[&str], key: &str, value: &str, dirty: &str, expected: &[&str]) {
    compare_footer(actions, key, Some(value), dirty, expected);
}

pub(super) fn compare_footer(
    actions: &[&str],
    key: &str,
    value: Option<&str>,
    dirty: &str,
    expected: &[&str],
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let (settings, filament, input) = fixture_inputs(root);
    let files = write_distinct_filaments(root, &filament);
    let filaments = format!("{};{}", files[0].display(), files[1].display());
    let argv = [
        "--debug",
        "0",
        "--arrange",
        "0",
        "--outputdir",
        "out",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
        "--load-filament-ids",
        "2",
    ]
    .into_iter()
    .chain(actions.iter().copied())
    .map(OsString::from)
    .chain([input.into_os_string()])
    .collect::<Vec<_>>();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let (native_report, native_gcode) = slice(runner.bin(), root, "native", &argv);
    let text = std::str::from_utf8(&native_gcode).unwrap();
    let prefix = format!("; {key} = ");
    let actual = text.lines().find_map(|line| line.strip_prefix(&prefix));
    assert_eq!(actual, value, "{key} footer at {root:?}");
    let dirty = format!("; different_settings_to_system = {dirty}");
    for line in ["; filament: 2", "; W9 active filament B", &dirty]
        .into_iter()
        .chain(expected.iter().copied())
    {
        assert!(
            text.lines().any(|actual| actual == line),
            "{line} at {root:?}"
        );
    }
    let (ares_report, ares_gcode) =
        slice(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert_eq!(ares_report, native_report, "whole report at {root:?}");
    assert!(ares_gcode == native_gcode, "whole G-code at {root:?}");
}

pub(super) fn rejects(actions: &[&str], diagnostic: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let argv = [
        "--outputdir",
        "out",
        "--arrange",
        "0",
        "--load-settings",
        "machine.json;process.json",
        "--load-filaments",
        "filament.json",
    ]
    .into_iter()
    .chain(actions.iter().copied())
    .map(OsString::from)
    .collect::<Vec<_>>();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let result = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert_eq!(result.status.code(), Some(2), "setup rejection at {root:?}");
    assert!(inventory(&root.join("ares/cwd/out")).is_empty(), "{root:?}");
    assert!(!root.join("ares/cwd/untouched").exists(), "{root:?}");
    if let Some(diagnostic) = diagnostic {
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            stderr.contains(diagnostic),
            "expected {diagnostic:?}, got {stderr:?} at {root:?}"
        );
    }
}
