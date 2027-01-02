use std::io::{Cursor, Read, Write};

use ares_core::{
    ConfigOverrides, FilamentSlotEdit, FlushingVolumes, GuiProfileSliceRequest, Placement,
    PlaterSession, ProfileSliceRequest, recalculate_flushing_volumes,
};
use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const TWO_TOOLS: &[u8] =
    include_bytes!("../../../tests/parity/type2-tower-entry-z/j1-two-tools.3mf");
const CUBE: &[u8] = include_bytes!("../../../tests/parity/cube10.stl");
const NOZZLES: usize = 2;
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

/// A single-extruder multi-material J1 project (two nozzles) with one slot per colour and the
/// given support flags. Each nozzle's cell `from -> to` holds `100 * (nozzle + 1) + 10 * from + to`.
fn project(colours: &[&str], support: &[&str]) -> Vec<u8> {
    let count = colours.len();
    let per_slot = |value: &str| json!(vec![value; count]);
    edit_settings(TWO_TOOLS, |settings| {
        settings["single_extruder_multi_material"] = json!("1");
        settings["filament_colour"] = json!(colours);
        settings["filament_multi_colour"] = json!(colours);
        settings["filament_colour_type"] = per_slot("1");
        settings["filament_settings_id"] = per_slot("Snapmaker J1 PLA");
        settings["filament_density"] = per_slot("1.24");
        settings["filament_diameter"] = per_slot("1.75");
        settings["filament_ids"] = per_slot("OFSa39yP");
        settings["filament_is_support"] = json!(support);
        settings["filament_self_index"] =
            json!((1..=count).map(|slot| slot.to_string()).collect::<Vec<_>>());
        settings["filament_flow_ratio"] = per_slot("0.98");
        settings["flush_volumes_vector"] = json!(
            (0..2 * count)
                .map(|entry| (100 + entry).to_string())
                .collect::<Vec<_>>()
        );
        settings["flush_volumes_matrix"] = json!(
            (0..NOZZLES * count * count)
                .map(|cell| {
                    let (nozzle, from, to) =
                        (cell / (count * count), cell / count % count, cell % count);
                    if from == to {
                        0
                    } else {
                        100 * (nozzle + 1) + 10 * from + to
                    }
                    .to_string()
                })
                .collect::<Vec<_>>()
        );
    })
}

fn data(session: &PlaterSession) -> FlushingVolumes {
    session
        .flushing_volumes(&ConfigOverrides::default())
        .unwrap()
}

fn recalculate(session: &mut PlaterSession, slot: Option<i32>) {
    session
        .edit_filament_slots(FilamentSlotEdit::Recalculate { slot })
        .unwrap();
}

/// The cells of a `count x count` table in the row or the column of the 0-based `slot`.
fn touches(cell: usize, count: usize, slot: usize) -> bool {
    cell / count == slot || cell % count == slot
}

const EDITED: [f64; 9] = [0.0, 500.0, 510.0, 520.0, 0.0, 530.0, 540.0, 550.0, 0.0];

fn edited_session(support: &[&str]) -> PlaterSession {
    let mut session = PlaterSession::load(project(&COLOURS, support)).unwrap();
    session
        .edit_filament_slots(FilamentSlotEdit::Flush {
            matrices: vec![EDITED.to_vec(), EDITED.to_vec()],
            multipliers: vec![1.5, 0.5],
        })
        .unwrap();
    session
}

// A filament preset change on slot `idx` runs auto_calc_flushing_volumes(idx) (Plater.cpp:13136-13137).
#[test]
fn recalculating_a_slot_rewrites_only_its_row_and_column_over_a_dialog_edit() {
    let mut session = edited_session(&["0", "0", "0"]);
    recalculate(&mut session, Some(2));
    let dialog = data(&session);
    for nozzle in &dialog.nozzles {
        for (cell, &edited) in EDITED.iter().enumerate() {
            let expected = if touches(cell, 3, 1) {
                nozzle.defaults[cell]
            } else {
                edited
            };
            assert_eq!(nozzle.matrix[cell], expected, "cell {cell}");
        }
    }
    assert_eq!(dialog.stored.flush_multiplier, [1.5, 0.5]);
}

// A printer change runs auto_calc_flushing_volumes(-1) (Plater.cpp:13035-13036), which discards
// every earlier matrix edit and leaves the multiplier.
#[test]
fn recalculating_every_slot_discards_the_matrix_edits_and_keeps_the_multiplier() {
    let mut session = edited_session(&["0", "0", "0"]);
    recalculate(&mut session, None);
    let dialog = data(&session);
    for nozzle in &dialog.nozzles {
        assert_eq!(nozzle.matrix, nozzle.defaults);
    }
    assert_eq!(dialog.stored.flush_multiplier, [1.5, 0.5]);
    assert!(dialog.modified);
    let saved = PlaterSession::load(session.save_project(&ConfigOverrides::default()).unwrap());
    assert_eq!(data(&saved.unwrap()), dialog);
}

// Plater.cpp:7101-7125: the transition from the recalculated slot into a support slot is kept.
#[test]
fn a_recalculation_keeps_the_transition_into_a_support_slot() {
    let mut session = edited_session(&["0", "0", "1"]);
    recalculate(&mut session, Some(1));
    for nozzle in &data(&session).nozzles {
        // [1 -> 3] keeps the edit; [3 -> 1] is recalculated from a support slot.
        assert_eq!(nozzle.matrix[2], EDITED[2]);
        assert_eq!(nozzle.matrix[6], nozzle.defaults[6]);
        assert!(nozzle.matrix[6] >= 700.0);
        assert_eq!(nozzle.matrix[1], nozzle.defaults[1]);
        assert_eq!(nozzle.matrix[3], nozzle.defaults[3]);
    }

    recalculate(&mut session, Some(3));
    for nozzle in &data(&session).nozzles {
        assert_eq!([nozzle.matrix[2], nozzle.matrix[5]], [230.0, 230.0]);
        assert_eq!(nozzle.matrix[6], nozzle.defaults[6]);
        assert_eq!(nozzle.matrix[7], nozzle.defaults[7]);
    }
}

// Plater.cpp:7032-7035: a mixed slot's row and column are never recalculated.
#[test]
fn recalculating_every_slot_keeps_a_mixed_slots_cells() {
    let source = edit_settings(&project(&COLOURS, &["0", "0", "0"]), |settings| {
        settings["filament_is_mixed"] = json!(["0", "0", "1"]);
        settings["filament_mixed_components"] = json!(["", "", "1,2"]);
        settings["filament_mixed_sublayer_ratios"] = json!(["", "", "1,1"]);
    });
    let mut session = PlaterSession::load(source).unwrap();
    let before = session
        .project()
        .settings()
        .project
        .print
        .flush_volumes_matrix
        .0
        .clone();
    recalculate(&mut session, None);
    let after = &session
        .project()
        .settings()
        .project
        .print
        .flush_volumes_matrix
        .0;
    let dialog = data(&session);
    for (nozzle, table) in dialog.nozzles.iter().enumerate() {
        let segment = &after[nozzle * 9..(nozzle + 1) * 9];
        for cell in 0..9 {
            if touches(cell, 3, 2) {
                assert_eq!(segment[cell], before[nozzle * 9 + cell], "cell {cell}");
            }
        }
        let physical = [segment[0], segment[1], segment[3], segment[4]];
        assert_eq!(physical.to_vec(), table.defaults);
    }
}

// Sidebar::add_filament: update_multi_material_filament_presets fills the new cells with
// vector[2i] + vector[2j+1] (PresetBundle.cpp:8663-8666), then auto_calc_flushing_volumes runs
// for the new slot (Plater.cpp:6029), which keeps its transition into a support slot.
#[test]
fn adding_a_slot_keeps_the_resized_transition_into_a_support_slot() {
    let mut session = PlaterSession::load(project(&COLOURS[..2], &["0", "1"])).unwrap();
    session.edit_filament_slots(FilamentSlotEdit::Add).unwrap();
    let dialog = data(&session);
    let vector = &dialog.stored.flush_volumes_vector;
    assert_eq!(vector.len(), 6);
    for nozzle in &dialog.nozzles {
        // [3 -> 2]: from the new slot into the support slot.
        assert_eq!(nozzle.matrix[7], vector[4] + vector[3]);
        for cell in [2, 5, 6] {
            assert_eq!(nozzle.matrix[cell], nozzle.defaults[cell], "cell {cell}");
        }
    }
    // The old cells stay.
    let segment = |nozzle: usize| {
        let matrix = &dialog.stored.flush_volumes_matrix;
        [matrix[nozzle * 9 + 1], matrix[nozzle * 9 + 3]]
    };
    assert_eq!(segment(0), [101.0, 110.0]);
    assert_eq!(segment(1), [201.0, 210.0]);
}

fn catalog() -> String {
    let filament = |name: &str, support: &str| {
        json!({"type": "filament", "name": name, "from": "system", "instantiation": "true",
            "filament_is_support": [support]})
    };
    json!({"vendors": [{
        "id": "Acme",
        "index": {
            "name": "Acme",
            "machine_model_list": [{"name": "Acme MM", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "printer.json"}],
            "process_list": [{"sub_path": "process.json"}],
            "filament_list": [{"sub_path": "pla.json"}, {"sub_path": "support.json"}]
        },
        "files": {
            "model.json": {"name": "Acme MM", "nozzle_diameter": "0.4"},
            "printer.json": {
                "type": "machine", "name": "Acme MM", "from": "system", "instantiation": "true",
                "printer_model": "Acme MM", "printer_variant": "0.4",
                "single_extruder_multi_material": "1", "nozzle_diameter": [0.4],
                "printable_area": ["0x0", "256x0", "256x256", "0x256"]
            },
            "process.json": {
                "type": "process", "name": "Standard", "from": "system", "instantiation": "true"
            },
            "pla.json": filament("Acme PLA", "0"),
            "support.json": filament("Acme Support", "1")
        }
    }], "imports": []})
    .to_string()
}

const STORED: [&str; 9] = ["0", "301", "302", "310", "0", "312", "320", "321", "0"];

fn selection_overrides() -> ConfigOverrides {
    ConfigOverrides::from_json(
        json!({"filament_colour": COLOURS, "flush_volumes_matrix": STORED,
            "flush_multiplier": ["0.5"]})
        .to_string()
        .as_bytes(),
    )
    .unwrap()
}

/// The defaults the dialog shows for the same selection, through a model's session.
async fn defaults(request: GuiProfileSliceRequest<'_>) -> Vec<f64> {
    let loaded = ares_core::read_model_file("cube10.stl", CUBE).unwrap();
    let session = PlaterSession::load_loaded_model_with_profiles(&loaded, request).unwrap();
    let dialog = session.flushing_volumes_with_profiles(request).unwrap();
    dialog.nozzles[0].defaults.clone()
}

// The recalculations run on the preset bundle with no model loaded (Plater.cpp:13035-13036,
// 13136-13137), so the selection takes them without a plater session.
#[tokio::test]
async fn the_selection_is_recalculated_without_a_model() {
    let catalog = catalog();
    let selection = json!({"machine": "Acme MM", "process": "Standard",
        "filaments": ["Acme PLA", "Acme PLA", "Acme Support"]})
    .to_string();
    let overrides = selection_overrides();
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename: "cube10.stl",
        catalog_json: &catalog,
        selection_json: &selection,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    });
    let defaults = defaults(request).await;
    let stored: Vec<f64> = STORED.iter().map(|value| value.parse().unwrap()).collect();

    let all = recalculate_flushing_volumes(request, None).unwrap();
    assert_eq!(all.flush_volumes_matrix, defaults);
    assert_eq!(all.flush_multiplier, [0.5]);
    assert_eq!([defaults[2], defaults[5]], [230.0, 230.0]);

    let one = recalculate_flushing_volumes(request, Some(vec![1])).unwrap();
    for cell in 0..9 {
        let expected = if touches(cell, 3, 0) && cell != 2 {
            defaults[cell]
        } else {
            stored[cell]
        };
        assert_eq!(one.flush_volumes_matrix[cell], expected, "cell {cell}");
    }
}

// auto_calc_flushing_volumes writes only flush_volumes_matrix (Plater.cpp:7127), so a recalculation
// leaves the slot list and palette the selection's, and a slot of the selection that the session's
// own project lacks recalculates nothing there.
#[test]
fn a_recalculation_leaves_the_slots_unedited_and_skips_a_missing_slot() {
    let mut session = PlaterSession::load(project(&COLOURS, &["0", "0", "0"])).unwrap();
    let before = data(&session);
    let slots = session
        .edit_filament_slots(FilamentSlotEdit::Recalculate { slot: Some(4) })
        .unwrap();
    assert!(!slots.edited);
    assert_eq!(data(&session), before);
    recalculate(&mut session, None);
    assert!(!session.filament_slots().edited);
    let dialog = data(&session);
    for nozzle in &dialog.nozzles {
        assert_eq!(nozzle.matrix, nozzle.defaults);
    }
    assert!(
        session
            .edit_filament_slots(FilamentSlotEdit::Recalculate { slot: Some(0) })
            .is_err()
    );
}
