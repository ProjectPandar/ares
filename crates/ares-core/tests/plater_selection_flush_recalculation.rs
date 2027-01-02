//! A printer change that shrinks the filament selection keeps the selection's
//! palette and flush matrix when a recorded flush recalculation is replayed
//! on the selection-composed project (`Plater.cpp:13035-13036`;
//! `PresetBundle.cpp:3914-4003,8598-8669` size the palette and matrix to the
//! selected presets before `auto_calc_flushing_volumes` runs).

use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use ares_core::{
    ConfigOverrides, FilamentSlotEdit, GuiProfileSliceRequest, Placement, PlaterSession,
    ProfileSliceRequest, recalculate_flushing_volumes,
};
use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const TWO_TOOLS: &[u8] =
    include_bytes!("../../../tests/parity/type2-tower-entry-z/j1-two-tools.3mf");
const COLOURS: [&str; 3] = ["#CF3020", "#307CC0", "#123456"];

fn edit_settings(source: &[u8], edit: impl Fn(&mut Value)) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        if member.name() != "Metadata/project_settings.config" {
            output.raw_copy_file(member).unwrap();
            continue;
        }
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
        edit(&mut settings);
        output
            .start_file(member.name(), SimpleFileOptions::default())
            .unwrap();
        output
            .write_all(&serde_json::to_vec(&settings).unwrap())
            .unwrap();
    }
    output.finish().unwrap().into_inner()
}

/// An embedded three-filament project on two nozzles: palette, settings list
/// and matrix (2 x 3 x 3) all agree at the embedded count.
fn project() -> Vec<u8> {
    let count = COLOURS.len();
    let per_slot = |value: &str| json!(vec![value; count]);
    edit_settings(TWO_TOOLS, |settings| {
        settings["single_extruder_multi_material"] = json!("1");
        settings["filament_colour"] = json!(COLOURS);
        settings["filament_multi_colour"] = json!(COLOURS);
        settings["filament_colour_type"] = per_slot("1");
        settings["filament_settings_id"] = per_slot("Snapmaker J1 PLA");
        settings["filament_density"] = per_slot("1.24");
        settings["filament_diameter"] = per_slot("1.75");
        settings["filament_ids"] = per_slot("OFSa39yP");
        settings["filament_is_support"] = json!(["0", "0", "0"]);
        settings["filament_self_index"] =
            json!((1..=count).map(|slot| slot.to_string()).collect::<Vec<_>>());
        settings["filament_flow_ratio"] = per_slot("0.98");
        settings["flush_volumes_vector"] = json!(
            (0..2 * count)
                .map(|entry| (100 + entry).to_string())
                .collect::<Vec<_>>()
        );
        settings["flush_volumes_matrix"] = json!(
            (0..2 * count * count)
                .map(|_| "0".to_string())
                .collect::<Vec<_>>()
        );
    })
}

fn catalog() -> String {
    let filament = json!({"type": "filament", "name": "Acme PLA", "from": "system",
        "instantiation": "true", "filament_is_support": ["0"]});
    json!({"vendors": [{
        "id": "Acme",
        "index": {
            "name": "Acme",
            "machine_model_list": [{"name": "Acme SM", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "printer.json"}],
            "process_list": [{"sub_path": "process.json"}],
            "filament_list": [{"sub_path": "pla.json"}]
        },
        "files": {
            "model.json": {"name": "Acme SM", "nozzle_diameter": "0.4"},
            "printer.json": {
                "type": "machine", "name": "Acme SM", "from": "system", "instantiation": "true",
                "printer_model": "Acme SM", "printer_variant": "0.4",
                "single_extruder_multi_material": "1", "nozzle_diameter": [0.4],
                "printable_area": ["0x0", "256x0", "256x256", "0x256"]
            },
            "process.json": {
                "type": "process", "name": "Standard", "from": "system", "instantiation": "true"
            },
            "pla.json": filament
        }
    }], "imports": []})
    .to_string()
}

#[test]
fn shrinking_to_one_filament_keeps_the_selection_palette_through_a_recorded_recalculation() {
    let catalog = catalog();
    let selection =
        json!({"machine": "Acme SM", "process": "Standard", "filaments": ["Acme PLA"]}).to_string();
    // The stored selection state after the shrink: one colour and a len-1
    // flush matrix for the one selected filament.
    let overrides = ConfigOverrides::from_json(
        json!({"filament_colour": ["#26A69A"], "flush_volumes_matrix": ["0"],
            "flush_multiplier": ["1"]})
        .to_string()
        .as_bytes(),
    )
    .unwrap();
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename: "project.3mf",
        catalog_json: &catalog,
        selection_json: &selection,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    });

    // A printer change recalculates every slot on the selection.
    let stored = recalculate_flushing_volumes(request, None).unwrap();
    assert_eq!(stored.flush_volumes_matrix.len(), 1);

    // The session records the recalculation against its embedded project.
    let mut session = PlaterSession::load(project()).unwrap();
    session
        .edit_filament_slots(FilamentSlotEdit::Recalculate { slot: None })
        .unwrap();

    // Replaying the record on the selection-composed project keeps the
    // one-filament palette and matrix.
    let dialog = session.flushing_volumes_with_profiles(request).unwrap();
    assert_eq!(dialog.colours, ["#26A69A"]);
    assert_eq!(dialog.stored.flush_volumes_matrix.len(), 1);
}

fn profiles() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../OrcaSlicer/resources/profiles")
}

fn raw_vendor(id: &str, lists: &[&str]) -> Value {
    let index: Value =
        serde_json::from_str(&fs::read_to_string(profiles().join(format!("{id}.json"))).unwrap())
            .unwrap();
    let mut files = serde_json::Map::new();
    let mut kept = json!({"name": index["name"]});
    for list in lists {
        kept[*list] = index[*list].clone();
        for entry in index[*list].as_array().unwrap() {
            let sub_path = entry["sub_path"].as_str().unwrap();
            let file = fs::read_to_string(profiles().join(id).join(sub_path)).unwrap();
            files.insert(sub_path.to_owned(), serde_json::from_str(&file).unwrap());
        }
    }
    json!({"id": id, "index": kept, "files": files})
}

fn h2d_catalog() -> String {
    let vendor = raw_vendor(
        "BBL",
        &[
            "machine_model_list",
            "machine_list",
            "process_list",
            "filament_list",
        ],
    );
    json!({"vendors": [vendor], "imports": []}).to_string()
}

fn flush_overrides(colours: &[&str], volume_types: &[&str]) -> ConfigOverrides {
    ConfigOverrides::from_json(
        json!({
            "filament_colour": colours,
            "filament_multi_colour": colours,
            "filament_colour_type": ["1", "1"],
            "nozzle_volume_type": volume_types,
            "flush_multiplier": ["1", "1"],
            "flush_volumes_vector": vec!["140"; 8],
            "flush_volumes_matrix": ["0", "140", "140", "0", "0", "140", "140", "0"]
        })
        .to_string()
        .as_bytes(),
    )
    .unwrap()
}

/// The two H2D routes with colours `#ABFECD`/`#30BD60`, against the two real 2.5.5 window
/// references: left nozzle from `w36-769-dataset-left`, right nozzle from `w36-769-dataset-ref`
/// and `w36-769-dataset-std`.
#[test]
fn h2d_flush_volumes_agree_on_both_routes_and_right_nozzle_volume_types() {
    let catalog = h2d_catalog();
    let selection = json!({
        "machine": "Bambu Lab H2D 0.4 nozzle",
        "process": "0.20mm Standard @BBL H2D",
        "filaments": ["Generic TPU @BBL H2D", "Bambu PLA Basic @BBL H2D"]
    })
    .to_string();
    let fixture = include_bytes!("../../../tests/parity/master-extruder-id/stock-right-only.3mf");
    let cases = [
        (
            ["Standard", "High Flow"],
            [0.0, 200.0, 424.0, 0.0, 0.0, 218.0, 442.0, 0.0],
        ),
        (
            ["Standard", "Standard"],
            [0.0, 200.0, 424.0, 0.0, 0.0, 215.0, 439.0, 0.0],
        ),
    ];
    for (volume_types, expected) in cases {
        let overrides_a = flush_overrides(&["#ABFECD", "#30BD60"], &volume_types);
        let request_a = GuiProfileSliceRequest(ProfileSliceRequest {
            filename: "selection.stl",
            catalog_json: &catalog,
            selection_json: &selection,
            plate: None,
            overrides: &overrides_a,
            placement: Placement::None,
        });
        let recalculated = recalculate_flushing_volumes(request_a, Some(vec![1, 2])).unwrap();
        assert_eq!(
            recalculated.flush_volumes_matrix, expected,
            "recalculate_flushing_volumes {volume_types:?}"
        );

        let overrides_b = flush_overrides(&["#F2754E", "#0000FF"], &volume_types);
        let request_b = GuiProfileSliceRequest(ProfileSliceRequest {
            filename: "stock-right-only.3mf",
            catalog_json: &catalog,
            selection_json: &selection,
            plate: None,
            overrides: &overrides_b,
            placement: Placement::None,
        });
        let mut session = PlaterSession::load(fixture.to_vec()).unwrap();
        session.apply_config_change(request_b).unwrap();
        for (slot, colour) in [
            (1, "#F2754E"),
            (1, "#ABFECD"),
            (2, "#0000FF"),
            (2, "#30BD60"),
        ] {
            session
                .edit_filament_slots(FilamentSlotEdit::Colour {
                    slot,
                    colours: vec![colour.into()],
                    gradient: false,
                })
                .unwrap();
        }
        assert_eq!(
            session
                .project()
                .settings()
                .project
                .print
                .flush_volumes_matrix
                .0,
            expected,
            "colour edits {volume_types:?}"
        );
    }
}
