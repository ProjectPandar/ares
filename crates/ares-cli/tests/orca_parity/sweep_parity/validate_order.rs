use super::{compare_refusal, temp_root};

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::{Value, json};

use crate::runner::{OrcaRunner, repo_root};

fn patched_zip(input: &[u8], mut patch: impl FnMut(&mut Value)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut value: Value = serde_json::from_slice(&bytes).unwrap();
            patch(&mut value);
            bytes = serde_json::to_vec(&value).unwrap();
        }
        output
            .start_file(
                member.name(),
                zip::write::SimpleFileOptions::default().compression_method(member.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn profile(relative: &str) -> String {
    repo_root()
        .join("OrcaSlicer/resources/profiles")
        .join(relative)
        .display()
        .to_string()
}

#[test]
fn tower_clearance_precedes_bed_compatibility_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-order-tower-bed-");
    let machine = profile("BBL/machine/Bambu Lab H2D 0.4 nozzle.json");
    let process = profile("BBL/process/0.20mm Standard @BBL H2D.json");
    let pla = profile("BBL/filament/Bambu PLA Basic @BBL H2D.json");
    let petg = profile("BBL/filament/Bambu PETG Matte @BBL H2D 0.4 nozzle.json");
    let model = repo_root().join("tests/parity/stl-exact-repeated-corners/repeat-chain.stl");
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{machine};{process}").into(),
        "--load-filaments".into(),
        format!("{pla};{petg}").into(),
        "--enable-prime-tower=1".into(),
        "--arrange".into(),
        "0".into(),
        "--ooze-prevention=1".into(),
        "--bottom-surface-filament-id=2".into(),
        "--top-surface-filament-id=2".into(),
        "--bottom-layer-direction=0".into(),
        "--slow-down-layers=4".into(),
        "--toolchange-cyclic-first-layer=1".into(),
        "--preheat-time=10".into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_refusal(&runner, &root, &argv, 192);
}

#[test]
fn mixed_tower_filament_precedes_layer_templates_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-order-mixed-tower-g92-");
    let input = root.join("gradient-tower.3mf");
    let bytes = patched_zip(
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/gradient-tower.3mf"),
        |value| {
            assert_eq!(value["wipe_tower_filament"], "0");
            assert_eq!(value["filament_is_mixed"], json!(["0", "0", "1"]));
            value["wipe_tower_filament"] = json!("3");
            value["before_layer_change_gcode"] = json!("G92 e0");
        },
    );
    fs::write(&input, bytes).unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    compare_refusal(&runner, &root, &argv, 205);
}
