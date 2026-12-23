//! By-object scoped `object_bottom_z` (`ToolOrdering.cpp:491`): the front
//! object layer bottom replaces the first extruding layer bottom, so
//! `fill_wipe_tower_partitions` (:1077-1101) and continuity (:1135-1186) stop
//! marking and seeding empty object-grid layers below a floating mesh.

use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};

use super::{ExportedCase, OrcaRunner, repo_root};
use crate as parity;

const FIXTURE: &str = "tests/parity/support-continuity/floating-indep1.3mf";
const ROOT: &str = "3D/3dmodel.model";
const SETTINGS: &str = "Metadata/project_settings.config";

fn rewrite(project: &[u8], mutate: impl Fn(&str, Vec<u8>) -> Vec<u8>) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(project)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        if member.is_dir() {
            output.add_directory(member.name(), options).unwrap();
            continue;
        }
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        let bytes = mutate(member.name(), bytes);
        output.start_file(member.name(), options).unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn by_object_settings(bytes: Vec<u8>, clearance: Option<&str>) -> Vec<u8> {
    let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
    let map = settings.as_object_mut().unwrap();
    map.insert("print_sequence".into(), json!("by object"));
    if let Some(clearance) = clearance {
        map.insert("extruder_clearance_height_to_rod".into(), json!(clearance));
        map.insert("extruder_clearance_height_to_lid".into(), json!(clearance));
    }
    serde_json::to_vec(&settings).unwrap()
}

fn single_by_object(project: &[u8]) -> Vec<u8> {
    rewrite(project, |name, bytes| match name {
        SETTINGS => by_object_settings(bytes, None),
        _ => bytes,
    })
}

fn second_object(project: &[u8]) -> Vec<u8> {
    rewrite(project, |name, bytes| match name {
        SETTINGS => by_object_settings(bytes, Some("100")),
        ROOT => {
            let model = String::from_utf8(bytes).unwrap();
            let start = model.find("  <object id=\"2\"").unwrap();
            let end = model[start..].find("</object>").unwrap() + start + "</object>".len();
            let duplicate = model[start..end]
                .replace("id=\"2\"", "id=\"3\"")
                .replace("00000001-61cb", "00000003-61cb");
            let item_start = model.find("  <item ").unwrap();
            let item_end = model[item_start..].find("/>").unwrap() + item_start + 2;
            let item = &model[item_start..item_end];
            let first = item.replace("110 110 25", "50 110 25");
            let second = item
                .replace("110 110 25", "170 110 25")
                .replace("objectid=\"2\"", "objectid=\"3\"")
                .replace("p:UUID=\"00000002", "p:UUID=\"00000003");
            let mut updated = model.clone();
            updated.replace_range(item_start..item_end, &format!("{first}\n{second}"));
            let start = updated.find("  <object id=\"2\"").unwrap();
            let end = updated[start..].find("</object>").unwrap() + start + "</object>".len();
            updated.insert_str(end, &format!("\n{duplicate}"));
            updated.into_bytes()
        }
        "Metadata/model_settings.config" => {
            let settings = String::from_utf8(bytes).unwrap();
            let start = settings.find("  <object id=\"2\">").unwrap();
            let end = settings[start..].find("</object>").unwrap() + start + "</object>".len();
            let duplicate = settings[start..end].replace("id=\"2\"", "id=\"3\"");
            let instance_start = settings.find("    <model_instance>").unwrap();
            let instance_end = settings[instance_start..]
                .find("</model_instance>")
                .unwrap()
                + instance_start
                + "</model_instance>".len();
            let second_instance = settings[instance_start..instance_end]
                .replace("value=\"2\"", "value=\"3\"")
                .replace("value=\"14\"", "value=\"15\"");
            let mut updated = settings;
            updated.insert_str(instance_end, &format!("\n{second_instance}"));
            let end = updated.find("  </object>").unwrap() + "  </object>".len();
            updated.insert_str(end, &format!("\n{duplicate}"));
            updated.into_bytes()
        }
        _ => bytes,
    })
}

fn check_complete(runner: &OrcaRunner, label: &str, project: Vec<u8>, layers: usize) {
    let root = runner.work.join("by-object-object-bottom");
    std::fs::create_dir_all(&root).unwrap();
    let name = label.rsplit('/').next().unwrap();
    let project_path = root.join(format!("{name}.3mf"));
    std::fs::write(&project_path, &project).unwrap();
    let output_dir = root.join(name);
    std::fs::create_dir_all(&output_dir).unwrap();
    let sliced = runner
        .slice_case(&ExportedCase {
            label: label.to_string(),
            project,
            project_path,
            output_dir,
        })
        .unwrap();
    let native = std::str::from_utf8(&sliced.reference).unwrap();
    assert!(
        native
            .lines()
            .any(|line| line == format!("; total layer number: {layers}")),
        "{label}: reference must emit {layers} layers"
    );
    assert_eq!(
        native.matches(";LAYER_CHANGE").count(),
        layers,
        "{label}: reference layer-change count"
    );
    let outcome = parity::compare_case(&sliced);
    assert_eq!(outcome.status, "PASS", "{label}: {}", outcome.detail);
}

fn run(runner: &OrcaRunner, label: &str, variant: fn(&[u8]) -> Vec<u8>, layers: usize) {
    let project = std::fs::read(repo_root().join(FIXTURE)).unwrap();
    check_complete(runner, label, variant(&project), layers);
}

#[test]
fn floating_by_object_single_object_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    run(
        &runner,
        "by-object-object-bottom/single",
        single_by_object,
        106,
    );
}

#[test]
fn floating_by_object_two_objects_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    run(&runner, "by-object-object-bottom/two", second_object, 212);
}

#[test]
fn floating_by_layer_control_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    run(
        &runner,
        "by-object-object-bottom/by-layer",
        |project| project.to_vec(),
        204,
    );
}
