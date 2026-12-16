use std::{ffi::OsString, fs, path::Path, process::Output};

use super::{OrcaRunner, inventory, normalized_gcode, normalized_report};
use crate::{
    case_support::cli_no_check::run, native_wall_clock::result_comparison_bytes, runner::repo_root,
};

pub(super) const A1: [&str; 3] = [
    "BBL/machine/Bambu Lab A1 0.4 nozzle.json",
    "BBL/process/0.20mm Standard @BBL A1.json",
    "BBL/filament/Bambu PLA Basic @BBL A1.json",
];
pub(super) const H2D: [&str; 3] = [
    "BBL/machine/Bambu Lab H2D 0.4 nozzle.json",
    "BBL/process/0.20mm Standard @BBL H2D.json",
    "BBL/filament/Bambu PLA Basic @BBL H2D.json",
];
pub(super) const MK4: [&str; 3] = [
    "Prusa/machine/Prusa MK4 0.4 nozzle.json",
    "Prusa/process/0.20mm Standard @MK4.json",
    "Prusa/filament/Generic PLA @Prusa MK4.json",
];
pub(super) const K1: [&str; 3] = [
    "Creality/machine/Creality K1 (0.4 nozzle).json",
    "Creality/process/0.20mm Standard @Creality K1 (0.4 nozzle).json",
    "Creality/filament/Generic PLA HF @Creality.json",
];
pub(super) const VORON_24: [&str; 3] = [
    "Voron/machine/Voron 2.4 300 0.4 nozzle.json",
    "Voron/process/0.20mm Standard @Voron.json",
    "OrcaFilamentLibrary/filament/Generic PLA @System.json",
];
pub(super) const QIDI_Q1_PRO: [&str; 3] = [
    "Qidi/machine/Qidi Q1 Pro 0.4 nozzle.json",
    "Qidi/process/0.20mm Standard @Qidi Q1 Pro.json",
    "Qidi/filament/Generic PLA @Qidi Q1 Pro 0.4 nozzle.json",
];
pub(super) const NEPTUNE_4: [&str; 3] = [
    "Elegoo/machine/EN4SERIES/Elegoo Neptune 4 0.4 nozzle.json",
    "Elegoo/process/EN4SERIES/0.20mm Standard @Elegoo N4 0.4 nozzle.json",
    "Elegoo/filament/EN4SERIES/Elegoo PLA @EN4 Series.json",
];
pub(super) const KOBRA_3: [&str; 3] = [
    "Anycubic/machine/Anycubic Kobra 3 0.4 nozzle.json",
    "Anycubic/process/0.16mm Optimal @Anycubic Kobra 3 0.4 nozzle.json",
    "Anycubic/filament/Anycubic PLA @Anycubic Kobra 3 0.4 nozzle.json",
];
pub(super) const X1_CARBON: [&str; 3] = [
    "BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json",
    "BBL/process/0.20mm Standard @BBL X1C.json",
    "BBL/filament/Bambu PLA Basic @BBL X1C.json",
];
pub(super) const P1S: [&str; 3] = [
    "BBL/machine/Bambu Lab P1S 0.4 nozzle.json",
    "BBL/process/0.20mm Standard @BBL X1C.json",
    "BBL/filament/Bambu PLA Basic @BBL P1S 0.4 nozzle.json",
];
pub(super) const ENDER_3: [&str; 3] = [
    "Creality/machine/Creality Ender-3 0.4 nozzle.json",
    "Creality/process/0.20mm Standard @Creality Ender3 0.4.json",
    "Creality/filament/CR-PLA @Ender-3-all.json",
];

pub(super) fn slice_args(
    [machine, process, filament]: [&str; 3],
    models: &[&str],
    options: &[&str],
) -> Vec<OsString> {
    let repo = repo_root();
    let profiles = repo.join("OrcaSlicer/resources/profiles");
    let mut args = vec![
        "--load-settings".into(),
        format!(
            "{};{}",
            profiles.join(machine).display(),
            profiles.join(process).display()
        )
        .into(),
        "--load-filaments".into(),
        profiles.join(filament).into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
    ];
    args.extend(options.iter().map(OsString::from));
    args.extend(
        models
            .iter()
            .map(|path| repo.join("tests/parity").join(path).into_os_string()),
    );
    args
}

pub(super) fn compare_refusal(runner: &OrcaRunner, argv: &[OsString], code: i32) -> Output {
    let root = runner.work_dir();
    let native = run(runner.bin(), root, "native", argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    assert_eq!(
        native.status.code(),
        Some(code.rem_euclid(256)),
        "{root:?} {native:?}"
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{root:?} {ares:?}"
    );
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let report = |engine: &str| {
        let out = root.join(engine).join("cwd/out");
        assert_eq!(inventory(&out), ["result.json"], "{out:?}");
        let bytes = fs::read(out.join("result.json")).unwrap();
        let result: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(result["return_code"], code, "{out:?}");
        assert_eq!(result["plate_index"], 1, "{out:?}");
        result_comparison_bytes(&bytes)
    };
    assert_eq!(report("ares"), report("native"), "{root:?}");
    native
}

pub(super) fn compare_log(runner: &OrcaRunner, expected: Option<&str>) -> Vec<u8> {
    let root = runner.work_dir();
    let read = |engine: &str| {
        let cwd = root.join(engine).join("cwd");
        let mut files = vec!["out/", "out/result.json"];
        files.extend(expected);
        files.sort_unstable();
        assert_eq!(
            crate::case_support::cli_no_check::inventory(&cwd),
            files,
            "{cwd:?}"
        );
        expected
            .map(|name| fs::read(cwd.join(name)).unwrap())
            .unwrap_or_default()
    };
    let native = read("native");
    assert_eq!(read("ares"), native, "{root:?}");
    native
}

#[test]
fn neptune_four_two_island_exclude_polygon_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let argv = slice_args(
        NEPTUNE_4,
        &["counterbore-partiallybridge/two-islands.stl"],
        &[],
    );
    let native = run(runner.bin(), root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert_eq!(native.status.code(), Some(0), "Native exit at {root:?}");
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares exit at {root:?}"
    );
    assert_eq!(ares.stdout, native.stdout, "stdout differs at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs at {root:?}");
    let out = |engine: &str| root.join(engine).join("cwd").join("out");
    let report = |dir: &Path| {
        assert_eq!(inventory(dir), ["plate_1.gcode", "result.json"], "{dir:?}");
        normalized_report(dir)
    };
    assert_eq!(
        report(&out("ares")),
        report(&out("native")),
        "result JSON differs at {root:?}"
    );
    let native_gcode = normalized_gcode(&out("native").join("plate_1.gcode"));
    let ares_gcode = normalized_gcode(&out("ares").join("plate_1.gcode"));
    assert!(!native_gcode.is_empty(), "empty G-code at {root:?}");
    assert_eq!(
        ares_gcode.split_inclusive(|byte| *byte == b'\n').count(),
        native_gcode.split_inclusive(|byte| *byte == b'\n').count(),
        "G-code line count differs at {root:?}"
    );
    assert_eq!(
        ares_gcode, native_gcode,
        "complete ordered G-code differs at {root:?}"
    );
}
