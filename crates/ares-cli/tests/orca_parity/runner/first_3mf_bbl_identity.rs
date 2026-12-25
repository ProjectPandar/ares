#![cfg(target_os = "linux")]
//! `is_BBL_printer` uses printer_model when non-empty, else the selected or
//! system printer name (`OrcaSlicer.cpp:6990-7005`).
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Map, Value};

use super::first_3mf_open_errors::observe;
use crate::{orca_job_appdir, runner::OrcaRunner};

const S: &[u8] =
    include_bytes!("../../../../../tests/parity/interface-shells/two-region-prism.3mf");

fn edit(change: impl Fn(&mut Map<String, Value>)) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(S)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut map: Map<String, Value> = serde_json::from_slice(&data).unwrap();
            change(&mut map);
            data = serde_json::to_vec(&map).unwrap();
        }
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        output.start_file(name, options).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn bbl_identity_follows_printer_model_and_system_name() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let root = tempfile::Builder::new()
        .prefix("first-3mf-bbl-identity-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let inputs = root.join("in");
    fs::create_dir(&inputs).unwrap();
    let foo = edit(|map| {
        map.insert("printer_model".to_owned(), Value::String("Foo".to_owned()));
        map.insert(
            "printer_settings_id".to_owned(),
            Value::String("Bambu Lab X1 Carbon 0.4 nozzle".to_owned()),
        );
    });
    let inherited = edit(|map| {
        map.remove("printer_model");
        map.insert(
            "printer_settings_id".to_owned(),
            Value::String("User Custom Printer".to_owned()),
        );
        map.insert(
            "inherits_group".to_owned(),
            serde_json::json!(["", "", "", "Bambu Lab X1 Carbon 0.4 nozzle"]),
        );
    });
    let job = orca_job_appdir::job_appdir(root.join("native-job"));
    for (name, bytes) in [("foo_model", foo), ("inherited_bbl", inherited)] {
        let input = inputs.join(format!("{name}.3mf"));
        fs::write(&input, bytes).unwrap();
        let args = ["--slice", "0", "--outputdir", "out"];
        let native = observe(
            runner.bin(),
            (&root, &job),
            (name, "slice0", "native"),
            &args,
            &input,
        );
        let ares = observe(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            (&root, &job),
            (name, "slice0", "ares"),
            &args,
            &input,
        );
        assert_eq!(native, ares, "fixture {name} at {:?}", root);
    }
}
