#![cfg(target_os = "linux")]

use crate::runner::native_command::Command;
use std::process::Output;
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Value, json};

const FIXTURE: &[u8] =
    include_bytes!("../../../../../tests/parity/validation/print-bed-two-plates.3mf");

#[test]
fn validation_errors_on_plate_two_keep_plate_index_like_native() {
    let cases: Vec<(&str, Vec<(&str, Value)>)> = vec![
        ("line-width", vec![("line_width", json!("0.1"))]),
        (
            "inner-wall-line-width",
            vec![("inner_wall_line_width", json!("0.1"))],
        ),
        (
            "bridge-line-width",
            vec![("bridge_line_width", json!("0.05"))],
        ),
        ("layer-height", vec![("layer_height", json!("0.9"))]),
        (
            "initial-layer-height",
            vec![("initial_layer_print_height", json!("0.9"))],
        ),
        (
            "layer-change-gcode",
            vec![("layer_change_gcode", json!("g92 e0"))],
        ),
        (
            "bed-filament",
            vec![
                ("curr_bed_type", json!("Cool Plate")),
                ("cool_plate_temp", json!(["0"])),
            ],
        ),
    ];
    for (label, changes) in cases {
        compare(label, &patched(&changes));
    }
}

fn patched(changes: &[(&str, Value)]) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(FIXTURE)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut changed = false;
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            for (key, value) in changes {
                config[*key] = value.clone();
            }
            bytes = serde_json::to_vec(&config).unwrap();
            changed = true;
        }
        output
            .start_file(
                member.name(),
                zip::write::SimpleFileOptions::default().compression_method(member.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    assert!(changed);
    output.finish().unwrap().into_inner()
}

fn compare(label: &str, input: &[u8]) {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("plate-index-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = root.join("input.3mf");
    fs::write(&project, input).unwrap();
    let native_dir = root.join("native");
    let ares_dir = root.join("ares");
    fs::create_dir(&native_dir).unwrap();
    fs::create_dir(&ares_dir).unwrap();
    let native = run(
        &root,
        "native",
        Command::new(runner.bin()).args(
            crate::runner::application::native_arguments(vec![
                "--slice".to_owned(),
                "2".to_owned(),
                "--outputdir".to_owned(),
                native_dir.display().to_string(),
                project.display().to_string(),
            ])
            .unwrap(),
        ),
    );
    let native_report = fs::read(native_dir.join("result.json")).unwrap();
    let native_json: Value = serde_json::from_slice(&native_report).unwrap();
    assert_ne!(native.status.code(), Some(0), "{label}: Native must reject");
    assert_eq!(
        native_json["plate_index"], 2,
        "{label}: Native plate_index: {root:?}"
    );

    let ares_gcode = ares_dir.join("plate_2.gcode");
    let mut cli = Command::new(env!("CARGO_BIN_EXE_ares"));
    cli.args(["slice", "--plate", "2", "-o"])
        .arg(&ares_gcode)
        .arg(&project);
    if let Some(supply) = crate::runner::application::project_supply().unwrap() {
        cli.arg("--project-preset-catalog")
            .arg(&supply.catalog_path);
    }
    let ares = run(&root, "ares", &mut cli);
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{label}: exit code: {root:?}"
    );
    assert_eq!(ares.stderr, native.stderr, "{label}: stderr: {root:?}");
    let ares_report = fs::read(ares_dir.join("result.json")).unwrap();
    let ares_json: Value = serde_json::from_slice(&ares_report).unwrap();
    assert_eq!(
        ares_json["plate_index"], 2,
        "{label}: Ares plate_index: {root:?}"
    );
    assert_eq!(
        crate::native_wall_clock::result_comparison_bytes(&ares_report),
        crate::native_wall_clock::result_comparison_bytes(&native_report),
        "{label}: complete result.json: {root:?}"
    );
    assert!(
        !ares_gcode.exists(),
        "{label}: no retained G-code: {root:?}"
    );
}

fn run(root: &Path, side: &str, command: &mut Command) -> Output {
    let argv: Vec<_> = std::iter::once(command.get_program())
        .chain(command.get_args())
        .map(|part| part.to_str().unwrap())
        .collect();
    fs::write(
        root.join(format!("{side}.argv.json")),
        serde_json::to_vec_pretty(&argv).unwrap(),
    )
    .unwrap();
    let output = command.current_dir(root).output().unwrap();
    fs::write(root.join(format!("{side}.stdout")), &output.stdout).unwrap();
    fs::write(root.join(format!("{side}.stderr")), &output.stderr).unwrap();
    fs::write(
        root.join(format!("{side}.exit")),
        format!("{}\n", output.status),
    )
    .unwrap();
    eprintln!("{side}: {root:?}");
    output
}
