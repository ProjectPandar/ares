use std::{fs, path::Path};

use serde::Deserialize;
use serde_json::{Value, json};

use super::super::export_3mf_sliced_rejection::{multiobject_project, rewrite_project};
use super::saved_build_transforms::{MODEL, assert_build_item, prism_stl};
use super::{STL, comparator, invoke, write_inputs};
use crate::OrcaRunner;

pub(super) const PROJECT: &str = "saved.3mf";
pub(super) const EXPORT: &str = "sliced.3mf";
pub(super) const SETTINGS: &str = "Metadata/model_settings.config";
pub(super) const TRANSLATION: &str = "1 0 0 0 1 0 0 0 1 128 128 1";
pub(super) const SECOND_TRANSLATION: &str = "1 0 0 0 1 0 0 0 1 176 128 1";
const TILT: &str = "1 0 0 0 0 1 0 -1 0 128 128 5";
pub(super) const TWO_FILAMENTS: &str = "filament.json;filament.json";

#[test]
fn saved_single_slot_keeps_one_entry_per_vector() {
    compare("filament.json", ("0", &[0]));
}

#[test]
fn saved_two_slots_keep_unused_slot_in_both_vectors() {
    compare(TWO_FILAMENTS, ("0 0", &[0, 0]));
}

#[test]
fn saved_slot_projection_preserves_slot_one_control() {
    compare_translated_slot(1, 1);
}

#[test]
fn saved_slot_projection_reports_slot_two_usage_and_order() {
    compare_translated_slot(2, 1);
}

#[test]
fn saved_slot_projection_reports_slot_three_usage_and_order() {
    compare_translated_slot(3, 1);
}

#[test]
fn saved_slot_projection_reports_slot_two_for_two_objects() {
    compare_translated_slot(2, 2);
}

#[test]
fn affine_object_selector_preserves_default_slot() {
    compare_slot_projection((1, 1), (1, TILT), TWO_FILAMENTS);
}

#[test]
fn affine_object_selector_preserves_in_range_slot() {
    compare_slot_projection((2, 2), (1, TILT), TWO_FILAMENTS);
}

#[test]
fn affine_object_selector_defaults_above_range_slot() {
    compare_slot_projection((3, 1), (1, TILT), TWO_FILAMENTS);
}

fn compare_translated_slot(slot: u32, objects: usize) {
    let filaments = if slot == 3 {
        "filament.json;filament.json;filament.json"
    } else {
        TWO_FILAMENTS
    };
    compare_slot_projection((slot, slot), (objects, TRANSLATION), filaments);
}

fn compare_slot_projection(
    (saved_slot, slot): (u32, u32),
    shape @ (objects, transform): (usize, &str),
    filaments: &str,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = saved_project(runner.bin(), &root.join("source/cwd"), filaments, transform);
    let source = if objects == 2 {
        multiobject_project(&source, false)
    } else {
        source
    };
    let project = rewrite_project(&source, |name, text| match name {
        SETTINGS => {
            let entry = "key=\"extruder\" value=\"1\"";
            assert_eq!(text.matches(entry).count(), objects);
            assert_eq!(text.matches("key=\"extruder\"").count(), objects);
            text.replace(entry, &format!("key=\"extruder\" value=\"{saved_slot}\""))
        }
        MODEL if objects == 2 => {
            let second = text
                .lines()
                .find(|line| line.contains("<item ") && line.contains("objectid=\"3\""))
                .unwrap();
            assert!(second.contains(TRANSLATION));
            text.replace(second, &second.replace(TRANSLATION, SECOND_TRANSLATION))
        }
        _ => text.to_owned(),
    });

    let native = export(
        runner.bin(),
        &root.join("native/cwd"),
        &project,
        "Native",
        shape,
    );
    let expected = slot_projection(&native, slot, objects);
    assert_eq!(expected.first_extruder, slot - 1);
    assert_eq!(expected.filament_list, (slot - 1).to_string());
    assert_eq!(expected.sequence, [slot]);
    for usage in [&expected.used_m, &expected.used_g] {
        let amount = usage.parse::<f64>().unwrap();
        assert!(amount.is_finite() && amount > 0.0);
        assert_eq!(*usage, format!("{amount:.2}"));
    }

    let ares = export(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root.join("ares/cwd"),
        &project,
        "Ares",
        shape,
    );
    assert_eq!(
        slot_projection(&ares, slot, objects),
        expected,
        "admitted Ares saved slot archive projection"
    );
    comparator::compare_members(native, ares);
}

fn compare(filaments: &str, expected: (&str, &[u32])) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let project = saved_project(
        runner.bin(),
        &root.join("source/cwd"),
        filaments,
        TRANSLATION,
    );
    let native = export(
        runner.bin(),
        &root.join("native/cwd"),
        &project,
        "Native",
        (1, TRANSLATION),
    );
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
        (1, TRANSLATION),
    );
    assert_eq!(
        plate_vectors(&ares),
        native_vectors,
        "admitted Ares sliced archive limit_filament_maps and optimal_assignment"
    );
    comparator::compare_members(native, ares);
}

pub(super) fn saved_project(
    native: &Path,
    cwd: &Path,
    filaments: &str,
    transform: &str,
) -> Vec<u8> {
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
                text.replace(item, &item.replace(old, transform))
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

pub(super) fn export(
    bin: &Path,
    cwd: &Path,
    project: &[u8],
    engine: &str,
    (objects, transform): (usize, &str),
) -> Vec<comparator::Member> {
    fs::create_dir_all(cwd).unwrap();
    fs::write(cwd.join(PROJECT), project).unwrap();
    let argv = ["--slice", "1", "--export-3mf", EXPORT, PROJECT];
    assert_eq!(
        invoke(bin, cwd, &argv),
        Some(0),
        "{engine} export in {cwd:?}"
    );
    let members = comparator::read_members(&cwd.join(EXPORT));
    let model = member(&members, MODEL);
    if objects == 1 {
        assert_build_item(model, transform);
    } else {
        let model = std::str::from_utf8(model).unwrap();
        let items = model
            .lines()
            .filter(|line| line.contains("<item "))
            .collect::<Vec<_>>();
        assert_eq!(items.len(), objects);
        for transform in [TRANSLATION, SECOND_TRANSLATION] {
            let attr = format!("transform=\"{transform}\"");
            assert!(items.iter().any(|item| item.contains(&attr)));
        }
    }
    members
}

pub(super) fn member<'a>(members: &'a [comparator::Member], name: &str) -> &'a [u8] {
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
    layer_filament_lists: LayerFilamentLists,
}

#[derive(Deserialize)]
struct LayerFilamentLists {
    layer_filament_list: LayerFilamentList,
}

#[derive(Deserialize)]
struct LayerFilamentList {
    #[serde(rename = "@filament_list")]
    filaments: String,
}

#[derive(Deserialize)]
struct Metadata {
    #[serde(rename = "@key")]
    key: String,
    #[serde(rename = "@value")]
    value: String,
}

#[derive(Debug, Deserialize)]
struct Filament {
    #[serde(rename = "@id")]
    id: u32,
    #[serde(rename = "@used_m")]
    used_m: String,
    #[serde(rename = "@used_g")]
    used_g: String,
}

#[derive(Debug, PartialEq)]
struct SlotProjection {
    first_extruder: u32,
    filament_list: String,
    used_m: String,
    used_g: String,
    sequence: Vec<u32>,
}

fn slot_projection(members: &[comparator::Member], slot: u32, objects: usize) -> SlotProjection {
    let metadata = String::from_utf8_lossy(member(members, SETTINGS));
    assert_eq!(
        metadata
            .matches(&format!("key=\"extruder\" value=\"{slot}\""))
            .count(),
        objects
    );
    assert_eq!(metadata.matches("key=\"extruder\"").count(), objects);
    let info: SliceInfo =
        quick_xml::de::from_reader(member(members, "Metadata/slice_info.config")).unwrap();
    let [used]: [Filament; 1] = info.plate.filament.try_into().unwrap();
    assert_eq!(used.id, 1);
    if slot != 1 {
        let weight = info
            .plate
            .metadata
            .iter()
            .find(|entry| entry.key == "weight")
            .unwrap();
        assert_eq!(weight.value, "");
    }
    let plate: Value = serde_json::from_slice(member(members, "Metadata/plate_1.json")).unwrap();
    let sequence: Value =
        serde_json::from_slice(member(members, "Metadata/filament_sequence.json")).unwrap();
    SlotProjection {
        first_extruder: serde_json::from_value(plate["first_extruder"].clone()).unwrap(),
        filament_list: info
            .plate
            .layer_filament_lists
            .layer_filament_list
            .filaments,
        used_m: used.used_m,
        used_g: used.used_g,
        sequence: serde_json::from_value(sequence["plate_1"]["sequence"].clone()).unwrap(),
    }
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
