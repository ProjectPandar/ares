use std::{fs, io::Read};

use super::support::{Runner, compare, replace_members};

const SIMPLE: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");
const CUBE: &[u8] = include_bytes!("../../../../tests/parity/cube10.stl");
const PLAIN: &[u8] = include_bytes!("../../../../tests/parity/export-stl-plain-raw/plain.3mf");
const MULTI: &[u8] = include_bytes!("../../../../tests/parity/export-stl-plain-raw/multi.3mf");
const PRUSA: &[u8] =
    include_bytes!("../../../../tests/parity/three-mf-geometry-import/prusa-absent.3mf");
const STEP: &[u8] = include_bytes!("../../../../tests/parity/export-stl-direct/cube.step");
const STP: &[u8] = include_bytes!("../../../../tests/parity/export-stl-direct/cube.stp");

fn member(input: &[u8], name: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(input)).unwrap();
    let mut bytes = Vec::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    bytes
}

fn edit_text(input: &[u8], name: &str, change: impl Fn(&str) -> String) -> Vec<u8> {
    let text = String::from_utf8(member(input, name)).unwrap();
    replace_members(input, &[(name, Some(change(&text).into_bytes()))])
}

#[test]
fn out_of_range_slice_with_stl_export_writes_success_report() {
    let Some(runner) = Runner::from_env("s12-slice-out-of-range") else {
        return;
    };
    let args = ["--slice", "2", "--export-stl", "--outputdir", "out"];
    let (native, _) = compare(
        &runner,
        "stl-slice-2-export-stl",
        ("cube10.stl", CUBE),
        &args,
        |_| {},
    );
    assert_eq!(native.code, Some(0));
    // The report comes last and still holds the warnings from loading.
    let process = r#"{"type":"process","name":"p","from":"system","brim_type":"foo"}"#;
    let (native, _) = compare(
        &runner,
        "stl-slice-2-export-stl-warning",
        ("cube10.stl", CUBE),
        &[&args[..], &["--load-settings", "process.json"]].concat(),
        |dir| fs::write(dir.join("process.json"), process).unwrap(),
    );
    assert_eq!(native.code, Some(0));
    let report = fs::read_to_string(native.dir.join("out/result.json")).unwrap();
    assert!(report.contains("config_value_substituted"), "{report}");
}

#[test]
fn out_of_range_slice_with_plain_3mf_exports_without_slicing() {
    let Some(runner) = Runner::from_env("s13-plain-slice-out-of-range") else {
        return;
    };
    for (label, input) in [
        ("prusa-absent-slice-2", PRUSA),
        ("plain-slice-2", PLAIN),
        ("multi-slice-2", MULTI),
    ] {
        let (native, _) = compare(
            &runner,
            label,
            ("saved.3mf", input),
            &["--slice", "2", "--export-stl", "--outputdir", "out"],
            |_| {},
        );
        assert_eq!(native.code, Some(0), "{label}");
    }
}

#[test]
fn step_inputs_are_refused_before_slice() {
    let Some(runner) = Runner::from_env("s14-step-before-slice") else {
        return;
    };
    for (label, input) in [("cube.step", STEP), ("cube.stp", STP)] {
        for slice in ["1", "-1"] {
            for args in [
                vec!["--slice", slice, "--export-stl", "--outputdir", "out"],
                vec!["--export-stl", "--outputdir", "out", "--slice", slice],
            ] {
                check_step(&runner, label, input, slice, &args);
            }
        }
    }
}

fn check_step(runner: &Runner, label: &str, input: &[u8], slice: &str, args: &[&str]) {
    let case = format!("{label}-slice-{slice}-{args:?}");
    let (native, _) = compare(runner, &case, (label, input), args, |_| {});
    assert_eq!(native.code, Some(250), "{case}");
}

#[test]
fn nonprintable_plate_failure_keeps_report_config_values() {
    let Some(runner) = Runner::from_env("s15-nonprintable-report") else {
        return;
    };
    let damaged = edit_text(SIMPLE, "3D/3dmodel.model", |text| {
        text.replacen("printable=\"1\"", "printable=\"0\"", 1)
    });
    for args in [
        vec!["--slice", "1", "--outputdir", "out"],
        vec!["--slice", "1", "--export-stl", "--outputdir", "out"],
    ] {
        let (native, _) = compare(
            &runner,
            "printable-zero-slice-1",
            ("saved.3mf", &damaged),
            &args,
            |dir| std::fs::create_dir_all(dir.join("out")).unwrap(),
        );
        assert_eq!(native.code, Some(206));
    }
}
