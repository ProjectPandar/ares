use crate::{
    cli_retained_input::normalize_generator, native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use super::stage_installed_cli;

const MK4_FIXTURE: &str = "adaptive-cubic-bodies/mk4-stock.3mf";
const X1C_FIXTURE: &str = "adaptive-cubic-bodies/x1c-stock.3mf";

struct Pair {
    runner: OrcaRunner,
    root: PathBuf,
    ares: PathBuf,
}

fn pair() -> Option<Pair> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let root = tempfile::Builder::new()
        .prefix("printer-settings-id-override-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let ares = stage_installed_cli(&root);
    Some(Pair { runner, root, ares })
}

fn fixture(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity")
        .join(relative)
}

/// Save the fixture with this lane's Native binary so the slice input is a
/// Native-resaved project (`saved.3mf`) rather than a checked-in file.
fn native_saved(pair: &Pair, label: &str, source: &Path) -> PathBuf {
    resave(
        pair,
        label,
        &["--export-3mf", "saved.3mf"],
        "saved.3mf",
        source,
    )
}

/// Produce the embedded-mismatch control through Native: resaving an MK4
/// project with `--printer-settings-id census` writes `printer_settings_id:
/// census` into `Metadata/project_settings.config` while leaving
/// `print_compatible_printers` as the MK4 list. Slicing `control.3mf` with no
/// override then exercises the embedded rejection path.
fn native_embedded_census(pair: &Pair, label: &str, source: &Path) -> PathBuf {
    resave(
        pair,
        label,
        &[
            "--export-3mf",
            "control.3mf",
            "--printer-settings-id",
            "census",
        ],
        "control.3mf",
        source,
    )
}

fn resave(pair: &Pair, label: &str, argv: &[&str], output: &str, source: &Path) -> PathBuf {
    let cwd = pair.root.join(format!("native-resave-{label}"));
    fs::create_dir_all(&cwd).unwrap();
    let result = crate::runner::native_command::output(
        Command::new(pair.runner.bin())
            .current_dir(&cwd)
            .args(argv)
            .arg(source),
    );
    assert!(
        result.status.success(),
        "Native resave failed ({:?}): stdout={:?} stderr={:?}; {cwd:?}",
        result.status.code(),
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr),
    );
    cwd.join(output)
}

enum Expect<'a> {
    Sliced(&'a str),
    Rejected(i32),
}

fn compare_slice(pair: &Pair, label: &str, input: &Path, options: &[&str], expect: Expect<'_>) {
    let (expected_status, printer_settings_id) = match expect {
        Expect::Sliced(printer_settings_id) => (0, Some(printer_settings_id)),
        Expect::Rejected(status) => (status, None),
    };
    let native_dir = pair.root.join(format!("{label}-native"));
    let ares_dir = pair.root.join(format!("{label}-ares"));
    fs::create_dir_all(&native_dir).unwrap();
    fs::create_dir_all(&ares_dir).unwrap();
    let args = ["--slice", "1", "--outputdir", "out"]
        .into_iter()
        .map(str::to_owned)
        .chain(options.iter().map(|value| (*value).to_owned()))
        .chain(std::iter::once(input.to_string_lossy().into_owned()))
        .collect::<Vec<_>>();
    let native = crate::runner::native_command::output(
        Command::new(pair.runner.bin())
            .current_dir(&native_dir)
            .args(&args),
    );
    let ares = crate::runner::native_command::output(
        Command::new(&pair.ares).current_dir(&ares_dir).args(&args),
    );
    assert_eq!(
        native.status.code(),
        Some(expected_status),
        "Native slice: stdout={:?} stderr={:?}; {native_dir:?}",
        String::from_utf8_lossy(&native.stdout),
        String::from_utf8_lossy(&native.stderr),
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares slice: stdout={:?} stderr={:?}; {ares_dir:?}",
        String::from_utf8_lossy(&ares.stdout),
        String::from_utf8_lossy(&ares.stderr),
    );
    assert_eq!(ares.stdout, native.stdout, "stdout; {ares_dir:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr; {ares_dir:?}");
    let gcode_path = |directory: &Path| directory.join("out/plate_1.gcode");
    let result_path = |directory: &Path| directory.join("out/result.json");
    if expected_status != 0 {
        assert!(!gcode_path(&native_dir).exists() && !gcode_path(&ares_dir).exists());
        assert!(!result_path(&native_dir).exists() && !result_path(&ares_dir).exists());
        return;
    }
    assert_eq!(
        result_comparison_bytes(&fs::read(result_path(&ares_dir)).unwrap()),
        result_comparison_bytes(&fs::read(result_path(&native_dir)).unwrap()),
        "result.json; {ares_dir:?}",
    );
    let native_gcode = normalize_generator(
        &fs::read_to_string(gcode_path(&native_dir)).unwrap(),
        "OrcaSlicer",
    );
    let ares_gcode =
        normalize_generator(&fs::read_to_string(gcode_path(&ares_dir)).unwrap(), "Ares");
    assert_eq!(ares_gcode, native_gcode, "whole G-code; {ares_dir:?}");
    let footer = format!(
        "; printer_settings_id = {}",
        printer_settings_id.expect("successful slice carries a footer")
    );
    assert!(
        ares_gcode.lines().any(|line| line == footer),
        "missing {footer:?}; {ares_dir:?}",
    );
}

#[test]
fn census_override_slices_native_resaved_mk4_and_x1c_projects() {
    let Some(pair) = pair() else {
        return;
    };
    for (label, fixture_path) in [("mk4", MK4_FIXTURE), ("x1c", X1C_FIXTURE)] {
        let saved = native_saved(&pair, label, &fixture(fixture_path));
        compare_slice(
            &pair,
            &format!("{label}-census"),
            &saved,
            &["--printer-settings-id", "census"],
            Expect::Sliced("census"),
        );
    }
}

#[test]
fn printer_override_outside_the_embedded_list_still_slices() {
    let Some(pair) = pair() else {
        return;
    };
    let saved = native_saved(&pair, "mk4-outside", &fixture(MK4_FIXTURE));
    for (label, value) in [("empty", ""), ("other-model", "Prusa MK3S 0.4 nozzle")] {
        compare_slice(
            &pair,
            &format!("mk4-printer-{label}"),
            &saved,
            &["--printer-settings-id", value],
            Expect::Sliced(value),
        );
    }
}

#[test]
fn matching_and_related_override_controls_keep_the_embedded_verdict() {
    let Some(pair) = pair() else {
        return;
    };
    let saved = native_saved(&pair, "mk4-controls", &fixture(MK4_FIXTURE));
    let cases: [(&str, &[&str], &str); 4] = [
        (
            "same-name",
            &["--printer-settings-id", "Prusa MK4 0.4 nozzle"],
            "Prusa MK4 0.4 nozzle",
        ),
        (
            "listed-name",
            &["--printer-settings-id", "Prusa MK4 0.6 nozzle"],
            "Prusa MK4 0.6 nozzle",
        ),
        (
            "print-settings",
            &["--print-settings-id", "census"],
            "Prusa MK4 0.4 nozzle",
        ),
        (
            "filament-settings",
            &["--filament-settings-id", "census"],
            "Prusa MK4 0.4 nozzle",
        ),
    ];
    for (label, options, printer_settings_id) in cases {
        compare_slice(
            &pair,
            &format!("mk4-{label}"),
            &saved,
            options,
            Expect::Sliced(printer_settings_id),
        );
    }
}

#[test]
fn native_resaved_embedded_mismatch_control_rejects_in_both_engines() {
    let Some(pair) = pair() else {
        return;
    };
    let saved = native_saved(&pair, "mk4-mismatch", &fixture(MK4_FIXTURE));
    let control = native_embedded_census(&pair, "mk4-mismatch", &saved);
    compare_slice(
        &pair,
        "mk4-embedded-mismatch",
        &control,
        &[],
        Expect::Rejected(239),
    );
}
