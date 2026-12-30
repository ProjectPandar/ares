use std::{
    fs,
    io::{Cursor, Read, Write},
};

use ares_core::GenerationMetadata;
use regex::Regex;
use serde_json::{Map, Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::super::{OrcaRunner, golden, result_code, write_input};
use super::{CANTILEVER, DISTINCT, STOCK, with_settings};
use crate::runner::{native_api_cli::NativeCase, stages};

pub(super) fn compare_custom_gcode(sequence: &str, kind: &str, prefix: &str) {
    let input = custom_gcode_project(sequence, kind);
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "belt custom G-code printing requires Native OrcaSlicer",
        );
        return;
    };
    NativeCase::slice_live(&runner, &input, prefix).compare(GenerationMetadata::default());
}

pub(super) fn custom_gcode_project(sequence: &str, kind: &str) -> Vec<u8> {
    let input = with_settings(DISTINCT, |config| {
        config.insert("print_sequence".into(), json!(sequence));
    });
    let event = match kind {
        "pause" => r#"<layer top_z="103.116" type="1" extruder="1" color="" extra="GUI pause"/>"#,
        "custom" => {
            r#"<layer top_z="103.116" type="4" extruder="1" color="" extra="M117 GUI custom"/>"#
        }
        "color" => r##"<layer top_z="103.116" type="0" extruder="1" color="#00FF00" extra=""/>"##,
        _ => panic!("unknown custom G-code kind: {kind}"),
    };
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<custom_gcodes_per_layer><plate><plate_info id=\"1\"/>{event}<mode value=\"SingleExtruder\"/></plate></custom_gcodes_per_layer>"
    );
    let mut reader = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut member = reader.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer
        .start_file(
            "Metadata/custom_gcode_per_layer.xml",
            SimpleFileOptions::default(),
        )
        .unwrap();
    writer.write_all(xml.as_bytes()).unwrap();
    writer.finish().unwrap().into_inner()
}

pub(super) fn support_project(sequence: &str) -> Vec<u8> {
    let first_mesh = support_mesh(1);
    let second_mesh = support_mesh(3);
    let input = super::super::super::rewrite_project(DISTINCT, |member, bytes| match member {
        "3D/Objects/cube10.stl_1.model" => first_mesh.clone(),
        "3D/Objects/block.stl_2.model" => second_mesh.clone(),
        _ => bytes,
    });
    with_settings(&input, |config| {
        config.insert("print_sequence".into(), json!(sequence));
        config.insert("enable_support".into(), json!("1"));
        config.insert("support_type".into(), json!("normal(auto)"));
        config.insert("support_style".into(), json!("grid"));
        config.insert("support_on_build_plate_only".into(), json!("0"));
        config.insert("brim_type".into(), json!("no_brim"));
        config.insert("brim_width".into(), json!("0"));
    })
}

pub(super) fn support_mesh(object_id: usize) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(CANTILEVER)).unwrap();
    let mut bytes = Vec::new();
    archive
        .by_name("3D/Objects/cube10.stl_1.model")
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    let mesh = String::from_utf8(bytes).unwrap();
    let mesh = Regex::new(r#"z="(-?\d+(?:\.\d+)?)""#)
        .unwrap()
        .replace_all(&mesh, |captures: &regex::Captures<'_>| {
            format!("z=\"{:.6}\"", captures[1].parse::<f64>().unwrap() * 0.4)
        })
        .into_owned();
    mesh.replacen(
        "<object id=\"1\"",
        &format!("<object id=\"{object_id}\""),
        1,
    )
    .into_bytes()
}

pub(super) fn compare(label: &str, input: &[u8], stock: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("belt sequential printing requires Native OrcaSlicer");
        return;
    };
    let input = with_settings(input, |config| {
        config.insert("print_sequence".into(), json!("by object"));
        if stock {
            config.extend(serde_json::from_str::<Map<String, Value>>(STOCK).unwrap());
        }
    });
    let native = NativeCase::slice_live(&runner, &input, label);
    let next = native
        .native
        .lines()
        .find(|line| {
            line.starts_with("; printing object ")
                && (line.contains(" id:1 ") || line.ends_with(" copy 1"))
        })
        .unwrap();
    let before = native.native.split_once(next).unwrap().0;
    let (before_layer, next_layer) = before.rsplit_once(";LAYER_CHANGE\n").unwrap();
    assert!(next_layer.contains("\n;HEIGHT:-"));
    let (_, after_wipe) = before_layer.rsplit_once(";WIPE_END\n").unwrap();
    let travels = after_wipe
        .lines()
        .filter(|line| line.starts_with("G1 "))
        .collect::<Vec<_>>();
    assert_eq!(travels.len(), if stock { 1 } else { 3 }, "{travels:?}");
    assert!(
        travels
            .iter()
            .all(|line| { line.starts_with("G1 X") && line.contains(" Y") && line.contains(" Z") })
    );
    native.compare(GenerationMetadata::default());
}

pub(super) fn compare_arranged(runner: &OrcaRunner, prefix: &str, input: &[u8]) {
    let work = runner.work_dir().join(prefix);
    fs::create_dir_all(&work).unwrap();
    let out = write_input(&work, input);
    let args = [
        "--arrange",
        "1",
        "--slice",
        "0",
        "--outputdir",
        "out",
        "input.3mf",
    ];
    stages::run(
        runner.bin(),
        args.map(str::to_owned),
        stages::Stage::Slice,
        &work,
    )
    .unwrap();
    let native = work.join("native");
    fs::rename(&out, &native).unwrap();
    fs::create_dir(&out).unwrap();
    let result = super::super::super::run_ares_with_args(&work, &args);
    assert!(
        result.status.success(),
        "Ares exited {} in {work:?}: {}",
        result.status,
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(result_code(&native), 0, "{work:?}");
    assert_eq!(result_code(&out), 0, "{work:?}");
    golden::compare_ordered_bytes_generator_only(
        &fs::read(native.join("plate_1.gcode")).unwrap(),
        &fs::read(out.join("plate_1.gcode")).unwrap(),
    )
    .unwrap_or_else(|error| panic!("{error}; {work:?}"));
}
