use std::{fs, path::Path};

use serde_json::{Map, Value, json};

use super::{Witness, configure_filaments};
use crate::object_emission_cases::belt_print::{
    ARGS, OrcaRunner, compare_project_with_native, project, rejects_project, rewrite_project,
    run_ares, stages,
};

const STANDARD: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/mixed-range-standard.3mf");
const STOCK: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/mixed-range-stock.3mf");
const CARTESIAN: &[u8] =
    include_bytes!("../../../../../../tests/parity/mixed-filament-runtime/alternating.3mf");
const BELT_ERROR: &str = "slot 2: component 2 out of range (max physical filament index is 1)";

#[test]
fn rejects_out_of_range_component_on_standard_belt() {
    compare_rejection("standard-belt", STANDARD, BELT_ERROR);
}

#[test]
fn rejects_out_of_range_component_on_stock_belt() {
    compare_rejection("stock-belt", STOCK, BELT_ERROR);
}

#[test]
fn rejects_out_of_range_component_on_cartesian_printer() {
    let input = edit_settings(CARTESIAN, |settings| {
        settings.get_mut("filament_mixed_components").unwrap()[2] = json!("1,3");
    });
    compare_rejection(
        "cartesian",
        &input,
        "slot 3: component 3 out of range (max physical filament index is 2)",
    );
}

#[test]
fn prints_belt_project_with_unmixed_slots() {
    let input = edit_settings(STANDARD, |settings| {
        settings.remove("filament_is_mixed");
        settings.remove("filament_mixed_components");
    });
    compare_project_with_native("unmixed-slots", input, |native| {
        assert_eq!(Witness::of(native).tools("Outer wall"), [0, 1]);
    });
}

#[test]
fn in_range_belt_components_do_not_admit_mixed_printing() {
    let input = edit_settings(&project(true, false, &[], false), |settings| {
        configure_filaments(settings, 3);
        settings.insert("filament_is_mixed".into(), json!(["0", "0", "1"]));
        settings.insert("filament_mixed_components".into(), json!(["", "", "1,2"]));
        settings.insert("outer_wall_filament_id".into(), json!("3"));
    });
    rejects_project(Some("materials"), input);
}

fn compare_rejection(name: &str, input: &[u8], detail: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("mixed-component rejection requires Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir().join(name);
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), input).unwrap();
    let native = stages::run(
        runner.bin(),
        ARGS.map(str::to_owned),
        stages::Stage::Slice,
        &work,
    )
    .unwrap_err()
    .captured
    .unwrap();
    let stderr =
        format!("Param values in 3mf/config error: \nfilament_mixed_components: {detail}\n");
    assert_eq!(native.code, Some(238), "{work:?}");
    assert_eq!(native.stderr, stderr.as_bytes(), "{work:?}");
    check_report(&out);
    fs::rename(&out, work.join("native")).unwrap();
    fs::create_dir(&out).unwrap();
    let actual = run_ares(&work);
    assert_eq!(
        actual.status.code(),
        native.code,
        "{work:?}: {}",
        String::from_utf8_lossy(&actual.stderr)
    );
    assert_eq!(actual.stderr, native.stderr, "{work:?}");
    check_report(&out);
}

fn check_report(out: &Path) {
    let report: Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], -18, "{out:?}");
    assert_eq!(
        report["error_string"], "Invalid parameter value(s) included in the 3mf file.",
        "{out:?}"
    );
    assert!(
        fs::read_dir(out).unwrap().all(|entry| {
            entry
                .unwrap()
                .path()
                .extension()
                .is_none_or(|ext| ext != "gcode")
        }),
        "unexpected G-code in {out:?}"
    );
}

fn edit_settings(input: &[u8], edit: impl Fn(&mut Map<String, Value>)) -> Vec<u8> {
    rewrite_project(input, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut settings: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        edit(&mut settings);
        serde_json::to_vec(&settings).unwrap()
    })
}
