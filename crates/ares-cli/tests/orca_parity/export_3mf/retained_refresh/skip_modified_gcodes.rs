use super::{DENSITY, END, Export, START, compare_output, export};
use crate::{OrcaRunner, case_support::cli_uptodate_refresh::partial_filament::fixture_with};
use serde_json::json;
use std::path::Path;

const COLUMNS: &str = "different_settings_to_system";
const DIRTY: &str = "filament_density;filament_end_gcode;filament_start_gcode";
const SKIP: &str = "--skip-modified-gcodes";
const SAVED: [&str; 2] = ["M117 SAVED SLOT 2\n", "M117 SAVED END 2\n"];
const EXPLICIT: [&str; 2] = ["M117 EXPLICIT SLOT 1\n", "M117 EXPLICIT END 1\n"];

#[test]
fn skip_full_refresh() {
    compare(false, true, true);
}

#[test]
fn skip_partial_refresh() {
    compare(true, true, true);
}

#[test]
fn skip_without_uptodate() {
    compare(false, false, true);
}

#[test]
fn skip_without_authored_columns() {
    compare(false, false, false);
}

#[test]
fn skip_partial_without_authored_columns() {
    compare(true, false, false);
}

fn compare(replace: bool, uptodate: bool, authored: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_with(|saved| {
        if authored {
            saved[COLUMNS] = json!(["", "", DIRTY, DIRTY]);
        }
    });
    let cases: &[(&str, &[&str])] = if uptodate {
        &[
            ("omitted", &["--uptodate"]),
            ("disabled", &["--uptodate", "--skip-modified-gcodes=false"]),
            ("enabled", &["--uptodate", SKIP]),
        ]
    } else {
        &[("omitted", &[]), ("enabled", &[SKIP])]
    };
    let run_cases = |bin: &Path, engine| -> Vec<Export> {
        cases
            .iter()
            .map(|&case| export(bin, &root, engine, replace, case))
            .collect()
    };
    let native = run_cases(runner.bin(), "native");
    let ares = run_cases(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    let [control, active] = [&native[0].settings, &native.last().unwrap().settings];
    let density = [
        if replace {
            "9.81"
        } else if authored {
            "1.26"
        } else {
            "9.91"
        },
        "9.92",
    ];
    let process = if replace { "enable_prime_tower" } else { "" };
    assert_eq!(control[DENSITY], json!(density));
    assert_eq!(active[DENSITY], control[DENSITY]);
    assert_eq!(
        control[COLUMNS],
        json!([
            process,
            "",
            if authored { DIRTY } else { "" },
            if authored { DIRTY } else { "" }
        ])
    );
    assert_eq!(
        active[COLUMNS],
        json!([
            process,
            "",
            if authored { DENSITY } else { "" },
            if authored { DIRTY } else { "" }
        ])
    );
    for (index, key) in [START, END].into_iter().enumerate() {
        assert_eq!(control[key][1], SAVED[index]);
        assert!(
            active[key][1]
                .as_str()
                .unwrap()
                .starts_with(if key == START {
                    "; filament start gcode"
                } else {
                    "; filament end gcode"
                })
        );
        if replace {
            assert_eq!(active[key][0], EXPLICIT[index]);
            assert_eq!(active[key][0], control[key][0]);
        } else {
            assert_eq!(active[key][0], active[key][1]);
        }
    }

    for ((&(label, _), expected), actual) in cases.iter().zip(&native).zip(&ares) {
        compare_output(expected, actual, &root, label);
        let keys = if label == "omitted" && authored && !uptodate {
            // Native's implicit refresh of unmarked values differs on the base.
            assert_eq!(actual.settings[DENSITY][1], "9.92");
            for (index, key) in [START, END].into_iter().enumerate() {
                assert_eq!(actual.settings[key][1], SAVED[index]);
            }
            &[COLUMNS][..]
        } else {
            &[START, END, DENSITY, COLUMNS][..]
        };
        for &key in keys {
            assert_eq!(
                actual.settings[key], expected.settings[key],
                "{key}: {root:?} {label}"
            );
        }
    }
}
