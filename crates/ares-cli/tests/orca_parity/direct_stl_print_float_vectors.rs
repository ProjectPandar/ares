use super::direct_stl_repeated_load_filaments::write_distinct_filaments;
use super::{OrcaRunner, OsString, Path, fixture_inputs, fs, inventory, run, slice};

#[test]
fn omission_preserves_loaded_presets() {
    compare(&["--slice", "0"], "filament_density", "1.24,1.24", ";;;");
}

#[test]
fn terminator_preserves_positional_input() {
    compare(
        &["--slice", "0", "--"],
        "filament_density",
        "1.24,1.24",
        ";;;",
    );
}

#[test]
fn single_float_vector_argument_matches_native() {
    compare_density(&["--filament-density", "1.37", "--slice", "0"], "1.37");
}

#[test]
fn joined_float_vector_replaces_loaded_values() {
    compare_density(
        &["--filament-density", "1.31,1.37", "--slice", "0"],
        "1.31,1.37",
    );
}

#[test]
fn float_vector_appends_across_slice_action() {
    compare_density(
        &[
            "--filament-density",
            "1.31",
            "--slice",
            "0",
            "--filament-density",
            "1.37",
        ],
        "1.31,1.37",
    );
}

#[test]
fn reverse_joined_float_vector_keeps_order() {
    compare_density(
        &["--filament-density", "1.37,1.31", "--slice", "0"],
        "1.37,1.31",
    );
}

#[test]
fn reverse_float_vector_append_accepts_attached_operand() {
    compare_density(
        &[
            "--slice",
            "0",
            "--filament-density",
            "1.37",
            "--filament-density=1.31",
        ],
        "1.37,1.31",
    );
}

#[test]
fn cost_float_vector_uses_the_same_intake() {
    compare(
        &["--filament-cost=31.25", "--slice", "0"],
        "filament_cost",
        "31.25",
        ";filament_cost;filament_cost;",
    );
}

#[test]
fn deferred_string_vector_is_rejected_before_input_io() {
    rejects(&[
        "--slice",
        "0",
        "--filament-start-gcode",
        "marker",
        "missing.stl",
    ]);
}

#[test]
fn malformed_float_vector_is_rejected_before_input_io() {
    rejects(&[
        "--slice",
        "0",
        "--filament-density",
        "1.37,bad",
        "missing.stl",
    ]);
}

#[test]
fn missing_float_vector_operand_creates_no_artifact() {
    rejects(&["--slice", "0", "missing.stl", "--filament-density"]);
}

#[test]
fn export_route_does_not_silently_discard_print_override() {
    rejects(&["--export-stl", "--filament-density=1.37", "missing.stl"]);
}

fn compare_density(actions: &[&str], value: &str) {
    compare(
        actions,
        "filament_density",
        value,
        ";filament_density;filament_density;",
    );
}

fn compare(actions: &[&str], key: &str, value: &str, dirty: &str) {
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
    for line in [
        "; filament: 2".to_owned(),
        format!("; {key} = {value}"),
        format!("; different_settings_to_system = {dirty}"),
    ] {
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

fn rejects(actions: &[&str]) {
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
}
