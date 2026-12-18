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

const SPIRAL_COMPANIONS: &[&str] = &[
    "--wall-loops=1",
    "--sparse-infill-density=0%",
    "--top-shell-layers=0",
];

#[test]
fn spiral_mode_alone_rejected_at_setup_as_native() {
    rejects_at_setup(
        &["--spiral-mode=1"],
        &[
            "sparse_infill_density: Invalid value when spiral vase mode is enabled: 20.000000",
            "top_shell_layers: Invalid value when spiral vase mode is enabled: 4",
            "wall_loops: Invalid value when spiral vase mode is enabled: 2",
        ],
    );
}

#[test]
fn spiral_mode_wall_loops_rejected_at_setup_as_native() {
    let mut options = vec!["--spiral-mode=1", "--wall-loops=2"];
    options.extend(SPIRAL_COMPANIONS[1..].iter().copied());
    rejects_at_setup(
        &options,
        &["wall_loops: Invalid value when spiral vase mode is enabled: 2"],
    );
}

#[test]
fn spiral_mode_support_rejected_at_setup_as_native() {
    let mut options = vec!["--spiral-mode=1"];
    options.extend(SPIRAL_COMPANIONS.iter().copied());
    options.push("--enable-support=1");
    rejects_at_setup(
        &options,
        &["enable_support: Invalid value when spiral vase mode is enabled: 1"],
    );
}

#[test]
fn spiral_mode_enforced_support_rejected_at_setup_as_native() {
    let mut options = vec!["--spiral-mode=1"];
    options.extend(SPIRAL_COMPANIONS.iter().copied());
    options.push("--enforce-support-layers=2");
    rejects_at_setup(
        &options,
        &["enforce_support_layers: Invalid value when spiral vase mode is enabled: 2"],
    );
}

#[test]
fn spiral_mode_valid_companions_slice_as_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("spiral slice requires Native OrcaSlicer");
        return;
    };
    let root = runner.work_dir();
    let mut options = vec!["--spiral-mode=1"];
    options.extend(SPIRAL_COMPANIONS.iter().copied());
    let argv = fixture_arguments(root, "0")(&options);
    let (native_report, native_gcode) = slice(runner.bin(), root, "native", &argv);
    let (ares_report, ares_gcode) =
        slice(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert_eq!(ares_report, native_report, "whole report at {root:?}");
    assert!(ares_gcode == native_gcode, "whole G-code at {root:?}");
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

pub(super) struct FooterCase<'a, 'b> {
    pub(super) key: &'a str,
    pub(super) value: Option<&'a str>,
    pub(super) dirty: &'a str,
    pub(super) expected: &'a [&'b str],
    pub(super) input: Option<&'a [u8]>,
}

pub(super) fn compare_footer(
    actions: &[&str],
    key: &str,
    value: Option<&str>,
    dirty: &str,
    expected: &[&str],
) {
    compare_footer_case(
        actions,
        FooterCase {
            key,
            value,
            dirty,
            expected,
            input: None,
        },
    );
}

pub(super) fn compare_footer_with_input(actions: &[&str], case: FooterCase<'_, '_>) {
    compare_footer_case(actions, case);
}

fn compare_footer_case(actions: &[&str], case: FooterCase<'_, '_>) {
    let FooterCase {
        key,
        value,
        dirty,
        expected,
        input: input_bytes,
    } = case;
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let (settings, filament, input) = fixture_inputs(root);
    if let Some(bytes) = input_bytes {
        fs::write(&input, bytes).unwrap();
    }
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
    let native = run(runner.bin(), root, "native", &argv);
    let result = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    let native_stderr = String::from_utf8_lossy(&native.stderr).replace("\r\n", "\n");
    let read_cli_error = native.status.code() == Some(if cfg!(unix) { 254 } else { -2 })
        && (native_stderr.starts_with("Need values for option --")
            || native_stderr.starts_with("Invalid value for option --")
            || native_stderr.starts_with("Invalid option --"));
    if read_cli_error {
        assert_eq!(
            result.status.code(),
            native.status.code(),
            "setup rejection at {root:?}"
        );
        assert_eq!(result.stderr, native.stderr, "stderr at {root:?}");
        assert!(!native.stdout.is_empty(), "Native stdout at {root:?}");
        assert!(!result.stdout.is_empty(), "Ares stdout at {root:?}");
        assert!(
            inventory(&root.join("native/cwd/out")).is_empty(),
            "{root:?}"
        );
    } else if diagnostic == Some("print options require one STL") {
        assert_eq!(result.status.code(), Some(2), "setup rejection at {root:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains("print options require one STL"),
            "route rejection at {root:?}"
        );
    } else {
        panic!(
            "unexpected Native outcome at {root:?}: status {:?}, stderr {native_stderr:?}",
            native.status.code()
        );
    }
    assert!(inventory(&root.join("ares/cwd/out")).is_empty(), "{root:?}");
    assert!(!root.join("ares/cwd/untouched").exists(), "{root:?}");
}

pub(super) fn rejects_before_native(actions: &[&str], token: &str) {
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
    let expected_exit = Some(if cfg!(unix) { 254 } else { -2 });
    assert_eq!(result.status.code(), expected_exit, "refusal at {root:?}");
    assert_eq!(
        String::from_utf8_lossy(&result.stderr).replace("\r\n", "\n"),
        format!("Invalid value for option --{token}\n\nsetup params error\n"),
        "rejection at {root:?}"
    );
    assert!(!result.stdout.is_empty(), "Ares stdout at {root:?}");
    assert!(inventory(&root.join("ares/cwd/out")).is_empty(), "{root:?}");
    assert!(!root.join("ares/cwd/untouched").exists(), "{root:?}");
}
