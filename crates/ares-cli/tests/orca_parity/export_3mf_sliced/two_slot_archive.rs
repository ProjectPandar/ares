use std::{fs, path::Path};

use serde::Deserialize;
use serde_json::{Value, json};

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::saved_build_transforms::{MODEL, assert_build_item, prism_stl};
use super::{STL, comparator, invoke, write_inputs};
use crate::OrcaRunner;

const PROJECT: &str = "saved.3mf";
const EXPORT: &str = "sliced.3mf";
const SETTINGS: &str = "Metadata/model_settings.config";
const TRANSLATION: &str = "1 0 0 0 1 0 0 0 1 128 128 1";

#[test]
fn saved_single_slot_keeps_one_entry_per_vector() {
    compare("filament.json", ("0", &[0]));
}

#[test]
fn saved_two_slots_keep_unused_slot_in_both_vectors() {
    compare("filament.json;filament.json", ("0 0", &[0, 0]));
}

fn compare(filaments: &str, expected: (&str, &[u32])) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let project = saved_project(runner.bin(), &root.join("source/cwd"), filaments);
    let native = export(runner.bin(), &root.join("native/cwd"), &project, "Native");
    let native_metadata = String::from_utf8_lossy(member(&native, SETTINGS));
    assert_eq!(
        native_metadata
            .matches("key=\"extruder\" value=\"1\"")
            .count(),
        1
    );
    assert_eq!(native_metadata.matches("key=\"extruder\"").count(), 1);
    let native_vectors = plate_vectors(&native);
    assert_eq!(
        (native_vectors.0.as_str(), native_vectors.1.as_slice()),
        expected
    );

    let ares = export(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root.join("ares/cwd"),
        &project,
        "Ares",
    );
    assert_eq!(
        plate_vectors(&ares),
        native_vectors,
        "admitted Ares sliced archive limit_filament_maps and optimal_assignment"
    );
    comparator::compare_members(native, ares);
}

fn saved_project(native: &Path, cwd: &Path, filaments: &str) -> Vec<u8> {
    fs::create_dir_all(cwd).unwrap();
    write_inputs(cwd);
    fs::write(cwd.join(STL), prism_stl()).unwrap();
    let process = cwd.join("process.json");
    let mut config: Value = serde_json::from_slice(&fs::read(&process).unwrap()).unwrap();
    config["brim_type"] = json!("no_brim");
    config["enable_prime_tower"] = json!("0");
    fs::write(process, serde_json::to_vec(&config).unwrap()).unwrap();
    let argv = [
        "--load-settings",
        "machine.json;process.json",
        "--load-filaments",
        filaments,
        "--export-3mf",
        PROJECT,
        STL,
    ];
    assert_eq!(invoke(native, cwd, &argv), Some(0));
    rewrite_project(
        &fs::read(cwd.join(PROJECT)).unwrap(),
        |name, text| match name {
            MODEL => {
                let item = text.lines().find(|line| line.contains("<item ")).unwrap();
                let (_, attr) = item.split_once("transform=\"").unwrap();
                let (old, _) = attr.split_once('"').unwrap();
                text.replace(item, &item.replace(old, TRANSLATION))
            }
            "Metadata/project_settings.config" => {
                let config: Value = serde_json::from_str(text).unwrap();
                let slots = config["filament_settings_id"].as_array().unwrap();
                assert_eq!(slots.len(), filaments.split(';').count());
                assert!(slots.iter().all(|slot| slot == &slots[0]));
                text.to_owned()
            }
            _ => text.to_owned(),
        },
    )
}

fn export(bin: &Path, cwd: &Path, project: &[u8], engine: &str) -> Vec<comparator::Member> {
    fs::create_dir_all(cwd).unwrap();
    fs::write(cwd.join(PROJECT), project).unwrap();
    let argv = ["--slice", "1", "--export-3mf", EXPORT, PROJECT];
    assert_eq!(
        invoke(bin, cwd, &argv),
        Some(0),
        "{engine} export in {cwd:?}"
    );
    let members = comparator::read_members(&cwd.join(EXPORT));
    assert_build_item(member(&members, MODEL), TRANSLATION);
    members
}

fn member<'a>(members: &'a [comparator::Member], name: &str) -> &'a [u8] {
    &members
        .iter()
        .find(|entry| entry.name == name)
        .unwrap()
        .bytes
}

#[derive(Deserialize)]
struct SliceInfo {
    plate: Plate,
}

#[derive(Deserialize)]
struct Plate {
    metadata: Vec<Metadata>,
    filament: Vec<Filament>,
}

#[derive(Deserialize)]
struct Metadata {
    #[serde(rename = "@key")]
    key: String,
    #[serde(rename = "@value")]
    value: String,
}

#[derive(Deserialize)]
struct Filament {
    #[serde(rename = "@id")]
    id: u32,
}

fn plate_vectors(members: &[comparator::Member]) -> (String, Vec<u32>) {
    let info: SliceInfo =
        quick_xml::de::from_reader(member(members, "Metadata/slice_info.config")).unwrap();
    let [used] = info.plate.filament.as_slice() else {
        panic!("expected exactly one used filament")
    };
    assert_eq!(used.id, 1);
    let limits = info
        .plate
        .metadata
        .into_iter()
        .filter(|entry| entry.key == "limit_filament_maps")
        .map(|entry| entry.value)
        .collect::<Vec<_>>();
    let [limit]: [String; 1] = limits.try_into().unwrap();
    let sequence: Value =
        serde_json::from_slice(member(members, "Metadata/filament_sequence.json")).unwrap();
    let assignment =
        serde_json::from_value(sequence["plate_1"]["optimal_assignment"].clone()).unwrap();
    (limit, assignment)
}
