use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

use super::{compare, outputs};
use crate::{
    artifacts,
    case_support::cli_no_check::run,
    runner::{OrcaRunner, repo_root},
};

const PLAIN: &[u8] = include_bytes!("../../../../../tests/parity/export-stl-plain-raw/plain.3mf");
const TWO_PLATES: &[u8] =
    include_bytes!("../../../../../tests/parity/custom-gcode-overview/two-plates.3mf");
const CUBE_STL: &[u8] = include_bytes!("../../../../../tests/parity/cube10.stl");
const TRUNCATED_3MF: &[u8] = include_bytes!("../../../../../tests/parity/model-load/truncated.3mf");
const INCOMPLETE_3MF: &[u8] =
    include_bytes!("../../../../../tests/parity/model-load/incomplete-model.3mf");

#[derive(Clone, Copy)]
struct Stock {
    machine: &'static str,
    process: &'static str,
    filament: &'static str,
}

const E3: Stock = Stock {
    machine: "Creality/machine/Creality Ender-3 0.4 nozzle.json",
    process: "Creality/process/0.20mm Standard @Creality Ender3 0.4.json",
    filament: "Creality/filament/CR-PLA @Ender-3-all.json",
};
const X1C: Stock = Stock {
    machine: "BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json",
    process: "BBL/process/0.20mm Standard @BBL X1C.json",
    filament: "BBL/filament/Bambu PLA Basic @BBL X1C.json",
};
const MK4: Stock = Stock {
    machine: "Prusa/machine/Prusa MK4 0.4 nozzle.json",
    process: "Prusa/process/0.20mm Standard @MK4.json",
    filament: "Prusa/filament/Generic PLA @Prusa MK4.json",
};
const K3: Stock = Stock {
    machine: "Anycubic/machine/Anycubic Kobra 3 0.4 nozzle.json",
    process: "Anycubic/process/0.16mm Optimal @Anycubic Kobra 3 0.4 nozzle.json",
    filament: "Anycubic/filament/Anycubic PLA @Anycubic Kobra 3 0.4 nozzle.json",
};

struct Case<'a> {
    input: &'a [u8],
    filename: &'a str,
    selection: &'a str,
    stock: Option<Stock>,
    exit: i32,
    return_code: i64,
    plate_index: u64,
    gcode: &'a [&'a str],
}

#[test]
fn selected_plate_slices_with_creality_stock_presets() {
    verify(Case {
        input: PLAIN,
        filename: "plain.3mf",
        selection: "1",
        stock: Some(E3),
        exit: 0,
        return_code: 0,
        plate_index: 1,
        gcode: &["plate_1.gcode"],
    });
}

#[test]
fn selected_plate_slices_with_bbl_stock_presets() {
    verify(Case {
        input: PLAIN,
        filename: "plain.3mf",
        selection: "1",
        stock: Some(X1C),
        exit: 0,
        return_code: 0,
        plate_index: 1,
        gcode: &["plate_1.gcode"],
    });
}

#[test]
fn selected_plate_slices_with_prusa_stock_presets() {
    verify(Case {
        input: PLAIN,
        filename: "plain.3mf",
        selection: "1",
        stock: Some(MK4),
        exit: 0,
        return_code: 0,
        plate_index: 1,
        gcode: &["plate_1.gcode"],
    });
}

#[test]
fn selected_plate_reports_k3_exclusion_conflict() {
    verify(Case {
        input: PLAIN,
        filename: "plain.3mf",
        selection: "1",
        stock: Some(K3),
        exit: 192,
        return_code: -64,
        plate_index: 1,
        gcode: &[],
    });
}

#[test]
fn selected_second_plate_slices_two_plate_project_with_stock_presets() {
    verify(Case {
        input: TWO_PLATES,
        filename: "two-plates.3mf",
        selection: "2",
        stock: Some(E3),
        exit: 0,
        return_code: 0,
        plate_index: 2,
        gcode: &["plate_2.gcode"],
    });
}

#[test]
fn selected_second_plain_plate_reports_without_gcode_for_creality_stock_presets() {
    verify(Case {
        input: PLAIN,
        filename: "plain.3mf",
        selection: "2",
        stock: Some(E3),
        exit: 0,
        return_code: 0,
        plate_index: 2,
        gcode: &[],
    });
}

#[test]
fn selected_second_plain_plate_reports_without_gcode_for_bbl_stock_presets() {
    verify(Case {
        input: PLAIN,
        filename: "plain.3mf",
        selection: "2",
        stock: Some(X1C),
        exit: 0,
        return_code: 0,
        plate_index: 2,
        gcode: &[],
    });
}

#[test]
fn selected_third_plate_of_two_plate_project_with_stock_presets_rejects_selection() {
    verify(Case {
        input: TWO_PLATES,
        filename: "two-plates.3mf",
        selection: "3",
        stock: Some(E3),
        exit: 254,
        return_code: -2,
        plate_index: 0,
        gcode: &[],
    });
}

#[test]
fn all_plates_slice_with_creality_stock_presets() {
    verify(Case {
        input: PLAIN,
        filename: "plain.3mf",
        selection: "0",
        stock: Some(E3),
        exit: 0,
        return_code: 0,
        plate_index: 0,
        gcode: &["plate_1.gcode"],
    });
}

#[test]
fn selected_plate_slices_stl_with_creality_stock_presets() {
    verify(Case {
        input: CUBE_STL,
        filename: "cube10.stl",
        selection: "1",
        stock: Some(E3),
        exit: 0,
        return_code: 0,
        plate_index: 1,
        gcode: &["plate_1.gcode"],
    });
}

#[test]
fn selected_plate_plain_project_without_presets_keeps_native_validation_failure() {
    verify(Case {
        input: PLAIN,
        filename: "plain.3mf",
        selection: "1",
        stock: None,
        exit: 205,
        return_code: -51,
        plate_index: 1,
        gcode: &[],
    });
}

#[test]
fn all_plates_truncated_3mf_with_stock_presets_reports_model_load_failure() {
    verify(Case {
        input: TRUNCATED_3MF,
        filename: "truncated.3mf",
        selection: "0",
        stock: Some(E3),
        exit: 250,
        return_code: -6,
        plate_index: 0,
        gcode: &[],
    });
}

#[test]
fn all_plates_incomplete_3mf_with_stock_presets_reports_model_load_failure() {
    verify(Case {
        input: INCOMPLETE_3MF,
        filename: "incomplete-model.3mf",
        selection: "0",
        stock: Some(E3),
        exit: 250,
        return_code: -6,
        plate_index: 0,
        gcode: &[],
    });
}

#[test]
fn selected_plate_truncated_3mf_with_stock_presets_reports_model_load_failure() {
    verify(Case {
        input: TRUNCATED_3MF,
        filename: "truncated.3mf",
        selection: "1",
        stock: Some(E3),
        exit: 250,
        return_code: -6,
        plate_index: 0,
        gcode: &[],
    });
}

fn verify(case: Case<'_>) {
    verify_with(case, &[], false);
}

#[test]
fn selected_second_plain_plate_replaces_stale_report_for_slice_and_export_stl() {
    for extra in [&[][..], &["--export-stl"][..]] {
        verify_with(
            Case {
                input: PLAIN,
                filename: "plain.3mf",
                selection: "2",
                stock: Some(X1C),
                exit: 0,
                return_code: 0,
                plate_index: 2,
                gcode: &[],
            },
            extra,
            true,
        );
    }
}

fn verify_with(case: Case<'_>, extra: &[&str], stale: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("stock-plate-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input_path = root.join(case.filename);
    fs::write(&input_path, case.input).unwrap();
    if stale {
        seed_stale(&root);
    }
    let mut argv = vec![
        OsString::from("--slice"),
        OsString::from(case.selection),
        OsString::from("--outputdir"),
        OsString::from("out"),
    ];
    if let Some(stock) = case.stock {
        let profiles = repo_root().join("OrcaSlicer/resources/profiles");
        let settings = format!(
            "{};{}",
            profiles.join(stock.machine).display(),
            profiles.join(stock.process).display()
        );
        argv.extend([
            OsString::from("--load-settings"),
            OsString::from(settings),
            OsString::from("--load-filaments"),
            profiles.join(stock.filament).into_os_string(),
        ]);
    }
    argv.extend(extra.iter().map(OsString::from));
    argv.push(input_path.into_os_string());

    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(
        native.status.code(),
        Some(case.exit),
        "{root:?}: {}",
        String::from_utf8_lossy(&native.stderr),
    );
    let native_cwd = root.join("native/cwd");
    let native_out = native_cwd.join("out");
    let report = report(&native_out.join("result.json"));
    assert_eq!(report["return_code"], case.return_code, "{root:?}");
    assert_eq!(report["plate_index"], case.plate_index, "{root:?}");
    assert_eq!(
        inventory(&native_out),
        expected_inventory(case.gcode, extra),
        "{root:?}"
    );
    let expected = outputs(&native_cwd, true, case.gcode);

    if stale {
        seed_stale(&root);
    }
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{root:?}: {}",
        String::from_utf8_lossy(&ares.stderr),
    );
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let actual_cwd = root.join("ares/cwd");
    let actual_out = actual_cwd.join("out");
    assert_eq!(
        inventory(&actual_out),
        expected_inventory(case.gcode, extra),
        "{root:?}"
    );
    let actual = outputs(&actual_cwd, true, case.gcode);
    compare(&expected, &actual, false, &root);
}

fn seed_stale(root: &Path) {
    let out = root.join("cwd/out");
    fs::create_dir_all(&out).unwrap();
    fs::write(
        out.join("result.json"),
        "{\"prepare_time\": 0, \"export_time\": 0, \"stale\": true}\n",
    )
    .unwrap();
}

fn report(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn expected_inventory(gcode: &[&str], extra: &[&str]) -> Vec<String> {
    let mut names = gcode
        .iter()
        .map(|name| (*name).to_owned())
        .collect::<Vec<_>>();
    if extra.contains(&"--export-stl") {
        names.push("stl/".to_owned());
    }
    names.push("result.json".to_owned());
    names.sort_unstable();
    names
}

fn inventory(directory: &Path) -> Vec<String> {
    let mut names = fs::read_dir(directory)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let name = entry.file_name().to_str().unwrap().to_owned();
            if entry.file_type().unwrap().is_dir() {
                format!("{name}/")
            } else {
                name
            }
        })
        .collect::<Vec<_>>();
    names.sort_unstable();
    names
}
