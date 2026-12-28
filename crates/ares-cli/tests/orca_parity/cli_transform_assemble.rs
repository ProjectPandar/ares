#![cfg(target_os = "linux")]

use std::fs;
use std::io::{Cursor, Read, Write};

use super::transform_convert_unit::{
    Case, compare_cases, compare_cases_ignoring_orientation_stdout,
};
use super::transform_fixtures::box_dims;

fn plain_production_3mf(project: &[u8]) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(project)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if name.starts_with("Metadata/") {
            continue;
        }
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if name.ends_with(".model") {
            let text = String::from_utf8(data).unwrap();
            data = text
                .lines()
                .filter(|line| !line.contains("name=\"Application\""))
                .collect::<Vec<_>>()
                .join("\n")
                .into_bytes();
        }
        output
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

pub(super) fn args(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| (*part).to_owned()).collect()
}

fn push_assemble_cases(
    cases: &mut Vec<Case>,
    input_label: &str,
    inputs: &[(String, Vec<u8>)],
    transform: &str,
    order: &str,
) {
    let base = if order == "before" {
        format!("{transform} --assemble")
    } else {
        format!("--assemble {transform}")
    }
    .split_whitespace()
    .map(str::to_owned)
    .collect::<Vec<_>>();
    for action in [
        "--slice 0",
        "--slice 1 --export-stls out/stls",
        "--export-settings out/s.json",
        "--export-stl",
    ] {
        let mut case_args = args(&action.split_whitespace().collect::<Vec<_>>());
        case_args.extend(base.clone());
        cases.push(Case {
            name: format!("A-{input_label}-{transform}-{order}-{action}"),
            args: case_args,
            inputs: inputs.to_vec(),
            presets: true,
        });
    }
}

#[test]
fn transform_assemble_and_ground_sequences_match_native() {
    let big = box_dims(12.0, 8.0, 20.0);
    let inch = box_dims(1.5, 1.2, 1.8);
    let overhang = fs::read(crate::runner::repo_root().join("tests/parity/overhang.stl")).unwrap();
    let saved = fs::read(
        crate::runner::repo_root().join("tests/parity/interface-shells/two-region-prism.3mf"),
    )
    .unwrap();
    let mut cases = Vec::new();
    let transforms = [
        "--scale 2",
        "--rotate 30",
        "--rotate-x 30",
        "--convert-unit",
        "--ground-largest-face",
        "--ground-face-point 6,4,20",
    ];
    for (input_label, inputs) in [
        ("one", vec![("big.stl".to_owned(), big.clone())]),
        (
            "two",
            vec![
                ("big.stl".to_owned(), big.clone()),
                ("inch.stl".to_owned(), inch.clone()),
            ],
        ),
    ] {
        for transform in transforms {
            for order in ["before", "after"] {
                push_assemble_cases(&mut cases, input_label, &inputs, transform, order);
            }
        }
    }
    for (name, case_args, inputs) in [
        (
            "B-normal-largest-slice",
            args(&[
                "--slice",
                "0",
                "--ground-face-normal",
                "0,0,1",
                "--ground-largest-face",
            ]),
            vec![("big.stl".to_owned(), big.clone())],
        ),
        (
            "B-largest-normal-slice",
            args(&[
                "--slice",
                "0",
                "--ground-largest-face",
                "--ground-face-normal",
                "0,0,1",
            ]),
            vec![("big.stl".to_owned(), big.clone())],
        ),
        (
            "B-saved-slice1",
            args(&[
                "--slice",
                "1",
                "--ground-face-normal",
                "0,0,1",
                "--ground-largest-face",
            ]),
            vec![("saved.3mf".to_owned(), saved.clone())],
        ),
        (
            "B-seed52",
            args(&[
                "--export-stl",
                "--arrange",
                "0",
                "--ground-largest-face",
                "--assemble",
                "--ground-face-point",
                "0,0,0",
            ]),
            vec![("overhang.stl".to_owned(), overhang.clone())],
        ),
        (
            "C-export-stl-miss",
            args(&[
                "--export-stl",
                "--arrange",
                "0",
                "--ground-face-point",
                "6,4,10",
            ]),
            vec![("big.stl".to_owned(), big.clone())],
        ),
        (
            "C-export-stls-miss",
            args(&["--export-stls", "out/stls", "--ground-face-point", "6,4,10"]),
            vec![("big.stl".to_owned(), big.clone())],
        ),
        (
            "C-pair-miss",
            args(&["--export-stl", "--ground-face-point", "6,4,10"]),
            vec![
                ("saved.3mf".to_owned(), saved.clone()),
                ("big.stl".to_owned(), big.clone()),
            ],
        ),
        (
            "C-pair-arrange0-miss",
            args(&[
                "--export-stl",
                "--arrange",
                "0",
                "--ground-face-point",
                "100,100,100",
            ]),
            vec![
                ("saved.3mf".to_owned(), saved.clone()),
                ("big.stl".to_owned(), big),
            ],
        ),
    ] {
        cases.push(Case {
            name: name.to_owned(),
            args: case_args,
            inputs,
            presets: name != "B-saved-slice1",
        });
    }
    let plain = plain_production_3mf(&saved);
    for (name, case_args) in [
        (
            "D-plain-export-stl-scale",
            args(&["--export-stl", "--arrange", "0", "--scale", "2"]),
        ),
        (
            "D-plain-export-stls-scale",
            args(&[
                "--export-stls",
                "out/stls",
                "--arrange",
                "0",
                "--scale",
                "2",
            ]),
        ),
        (
            "D-plain-export-stl",
            args(&["--export-stl", "--arrange", "0"]),
        ),
    ] {
        cases.push(Case {
            name: name.to_owned(),
            args: case_args,
            inputs: vec![("plain.3mf".to_owned(), plain.clone())],
            presets: true,
        });
    }
    let edge = box_dims(0.5, 0.4, 0.3);
    let mut orientation_cases = Vec::new();
    for (name, case_args, inputs) in [
        (
            "E-orient-rotate-x",
            args(&[
                "--export-stl",
                "--arrange",
                "0",
                "--orient",
                "1",
                "--rotate-x",
                "17",
            ]),
            vec![("edge.stl".to_owned(), edge.clone())],
        ),
        (
            "E-orient-rotate-rotate-x",
            args(&[
                "--export-stl",
                "--arrange",
                "0",
                "--rotate",
                "90",
                "--orient",
                "1",
                "--rotate-x",
                "17",
            ]),
            vec![("edge.stl".to_owned(), edge.clone())],
        ),
        (
            "E-orient-rotate-y-scale",
            args(&[
                "--export-stls",
                "out/stls",
                "--arrange",
                "0",
                "--orient",
                "1",
                "--rotate-y",
                "90",
                "--scale",
                "2",
            ]),
            vec![("inch.stl".to_owned(), inch.clone())],
        ),
    ] {
        orientation_cases.push(Case {
            name: name.to_owned(),
            args: case_args,
            inputs,
            presets: true,
        });
    }
    compare_cases(&cases);
    compare_cases_ignoring_orientation_stdout(&orientation_cases);
}
