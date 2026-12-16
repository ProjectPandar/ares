use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

use super::{compare, outputs};
use crate::{
    artifacts,
    case_support::cli_no_check::run,
    runner::{OrcaRunner, repo_root},
};

const TWO_OBJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-layer-object-labels/two-object.3mf");
const CUBE_CONTROL: &[u8] =
    include_bytes!("../../../../../tests/parity/mesh-edge-pairing/cube-control.3mf");
const TWO_PLATES: &[u8] =
    include_bytes!("../../../../../tests/parity/custom-gcode-overview/two-plates.3mf");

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
const Q1: Stock = Stock {
    machine: "Qidi/machine/Qidi Q1 Pro 0.4 nozzle.json",
    process: "Qidi/process/0.20mm Standard @Qidi Q1 Pro.json",
    filament: "Qidi/filament/Generic PLA @Qidi Q1 Pro 0.4 nozzle.json",
};
const K3: Stock = Stock {
    machine: "Anycubic/machine/Anycubic Kobra 3 0.4 nozzle.json",
    process: "Anycubic/process/0.16mm Optimal @Anycubic Kobra 3 0.4 nozzle.json",
    filament: "Anycubic/filament/Anycubic PLA @Anycubic Kobra 3 0.4 nozzle.json",
};
const X1C: Stock = Stock {
    machine: "BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json",
    process: "BBL/process/0.20mm Standard @BBL X1C.json",
    filament: "BBL/filament/Bambu PLA Basic @BBL X1C.json",
};

struct Case<'a> {
    input: &'a [u8],
    filename: &'a str,
    selection: &'a str,
    stock: Stock,
    gcode: &'a [&'a str],
    plate_index: u64,
}

#[test]
fn loaded_e3_stock_recenters_two_object_selector_zero() {
    verify(Case {
        input: TWO_OBJECT,
        filename: "two-object.3mf",
        selection: "0",
        stock: E3,
        gcode: &["plate_1.gcode"],
        plate_index: 0,
    });
}

#[test]
fn loaded_e3_stock_recenters_two_object_selector_one() {
    verify(Case {
        input: TWO_OBJECT,
        filename: "two-object.3mf",
        selection: "1",
        stock: E3,
        gcode: &["plate_1.gcode"],
        plate_index: 1,
    });
}

#[test]
fn loaded_x1c_stock_overlays_two_object_selector_zero() {
    verify(Case {
        input: TWO_OBJECT,
        filename: "two-object.3mf",
        selection: "0",
        stock: X1C,
        gcode: &["plate_1.gcode"],
        plate_index: 0,
    });
}

#[test]
fn loaded_x1c_stock_overlays_two_object_selector_one() {
    verify(Case {
        input: TWO_OBJECT,
        filename: "two-object.3mf",
        selection: "1",
        stock: X1C,
        gcode: &["plate_1.gcode"],
        plate_index: 1,
    });
}

#[test]
fn loaded_q1_stock_recenters_cube_control_selector_zero() {
    verify(Case {
        input: CUBE_CONTROL,
        filename: "cube-control.3mf",
        selection: "0",
        stock: Q1,
        gcode: &["plate_1.gcode"],
        plate_index: 0,
    });
}

#[test]
fn loaded_q1_stock_recenters_cube_control_selector_one() {
    verify(Case {
        input: CUBE_CONTROL,
        filename: "cube-control.3mf",
        selection: "1",
        stock: Q1,
        gcode: &["plate_1.gcode"],
        plate_index: 1,
    });
}

#[test]
fn loaded_k3_stock_recenters_two_plates_selector_zero() {
    verify(Case {
        input: TWO_PLATES,
        filename: "two-plates.3mf",
        selection: "0",
        stock: K3,
        gcode: &["plate_1.gcode", "plate_2.gcode"],
        plate_index: 0,
    });
}

#[test]
fn loaded_k3_stock_recenters_two_plates_selector_one() {
    verify(Case {
        input: TWO_PLATES,
        filename: "two-plates.3mf",
        selection: "1",
        stock: K3,
        gcode: &["plate_1.gcode"],
        plate_index: 1,
    });
}

#[test]
fn loaded_k3_stock_recenters_two_plates_selector_two() {
    verify(Case {
        input: TWO_PLATES,
        filename: "two-plates.3mf",
        selection: "2",
        stock: K3,
        gcode: &["plate_2.gcode"],
        plate_index: 2,
    });
}

#[test]
fn loaded_x1c_stock_recenters_two_plates_selector_zero() {
    verify(Case {
        input: TWO_PLATES,
        filename: "two-plates.3mf",
        selection: "0",
        stock: X1C,
        gcode: &["plate_1.gcode", "plate_2.gcode"],
        plate_index: 0,
    });
}

#[test]
fn loaded_x1c_stock_recenters_two_plates_selector_one() {
    verify(Case {
        input: TWO_PLATES,
        filename: "two-plates.3mf",
        selection: "1",
        stock: X1C,
        gcode: &["plate_1.gcode"],
        plate_index: 1,
    });
}

#[test]
fn loaded_x1c_stock_recenters_two_plates_selector_two() {
    verify(Case {
        input: TWO_PLATES,
        filename: "two-plates.3mf",
        selection: "2",
        stock: X1C,
        gcode: &["plate_2.gcode"],
        plate_index: 2,
    });
}

fn verify(case: Case<'_>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("stock-ordered-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input_path = root.join(case.filename);
    fs::write(&input_path, case.input).unwrap();
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let settings = format!(
        "{};{}",
        profiles.join(case.stock.machine).display(),
        profiles.join(case.stock.process).display()
    );
    let argv = vec![
        OsString::from("--slice"),
        OsString::from(case.selection),
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("--load-settings"),
        OsString::from(settings),
        OsString::from("--load-filaments"),
        profiles.join(case.stock.filament).into_os_string(),
        input_path.into_os_string(),
    ];

    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "{root:?}: {}",
        String::from_utf8_lossy(&native.stderr),
    );
    let native_cwd = root.join("native/cwd");
    let native_out = native_cwd.join("out");
    let report = report(&native_out.join("result.json"));
    assert_eq!(report["return_code"], 0, "{root:?}");
    assert_eq!(report["plate_index"], case.plate_index, "{root:?}");
    assert_eq!(
        inventory(&native_out),
        expected_inventory(case.gcode),
        "{root:?}"
    );
    let expected = outputs(&native_cwd, true, case.gcode);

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
        expected_inventory(case.gcode),
        "{root:?}"
    );
    let actual = outputs(&actual_cwd, true, case.gcode);
    compare(&expected, &actual, false, &root);
}

fn report(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn expected_inventory(gcode: &[&str]) -> Vec<String> {
    let mut names = gcode
        .iter()
        .map(|name| (*name).to_owned())
        .collect::<Vec<_>>();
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
