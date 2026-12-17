use std::io::{Cursor, Read, Write};

use ares_core::{ConfigOverrides, FilamentSlotEdit, FilamentSlots, PlaterSession};
use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

#[path = "plater_filament_slot_colour/plain_plate_overrides.rs"]
mod plain_plate_overrides;
#[path = "plater_filament_slot_colour/profile_replay.rs"]
mod profile_replay;

const TWO_TOOLS: &[u8] =
    include_bytes!("../../../tests/parity/type2-tower-entry-z/j1-two-tools.3mf");
const NOZZLES: usize = 2;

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

/// A single-extruder multi-material J1 project with one physical slot per colour.
/// Each nozzle's matrix cell `from -> to` holds `100 * nozzle + 10 * from + to`.
fn slots(colours: &[&str], edit: impl Fn(&mut Value)) -> Vec<u8> {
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
        settings["filament_is_support"] = per_slot("0");
        settings["filament_self_index"] =
            json!((1..=count).map(|slot| slot.to_string()).collect::<Vec<_>>());
        settings["filament_flow_ratio"] = per_slot("0.98");
        settings["flush_volumes_vector"] = json!(vec!["140"; 2 * count]);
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
        edit(settings);
    })
}

fn matrix(session: &PlaterSession) -> Vec<f64> {
    session
        .project()
        .settings()
        .project
        .print
        .flush_volumes_matrix
        .0
        .clone()
}

/// The flush volume of `from -> to` (0-based slots) on `nozzle` in a `count`-slot matrix.
fn cell(matrix: &[f64], count: usize, (nozzle, from, to): (usize, usize, usize)) -> f64 {
    matrix[nozzle * count * count + from * count + to]
}

fn colour(slot: i32, colours: &[&str], gradient: bool) -> FilamentSlotEdit {
    FilamentSlotEdit::Colour {
        slot,
        colours: colours.iter().map(|colour| (*colour).to_owned()).collect(),
        gradient,
    }
}

fn saved_settings(archive: Vec<u8>) -> Value {
    let mut archive = ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut member = archive.by_name("Metadata/project_settings.config").unwrap();
    let mut bytes = Vec::new();
    member.read_to_end(&mut bytes).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[test]
fn recolouring_a_slot_recomputes_only_its_transitions_like_an_added_slot_of_that_colour() {
    let original = slots(&["#CF3020", "#307CC0", "#123456"], |_| {});
    let mut session = PlaterSession::load(original.clone()).unwrap();
    let fixture = matrix(&session);
    // Add gives a new slot the first palette colour, #00C1AE, and initialises its transitions.
    let mut added = PlaterSession::load(slots(&["#CF3020", "#123456"], |_| {})).unwrap();
    let reference = added.edit_filament_slots(FilamentSlotEdit::Add).unwrap();
    assert_eq!(reference.slots[2].colour, "#00C1AE");
    let reference = matrix(&added);

    let view = session
        .edit_filament_slots(colour(2, &["#00c1ae", "#0055ff"], true))
        .unwrap();
    let slot = &view.slots[1];
    assert_eq!(
        (slot.colour.as_str(), slot.colours.as_slice(), slot.gradient),
        (
            "#00C1AE",
            ["#00C1AE".to_owned(), "#0055FF".to_owned()].as_slice(),
            true
        )
    );
    assert!(view.edited);
    let recoloured = matrix(&session);
    for nozzle in 0..NOZZLES {
        // The gradient's transitions follow its primary colour.
        for (session_cell, reference_cell) in [
            ((0, 1), (0, 2)),
            ((1, 0), (2, 0)),
            ((1, 2), (2, 1)),
            ((2, 1), (1, 2)),
        ] {
            let (from, to) = session_cell;
            let recomputed = cell(&recoloured, 3, (nozzle, from, to));
            assert_eq!(
                recomputed,
                cell(&reference, 3, (nozzle, reference_cell.0, reference_cell.1))
            );
            assert_ne!(recomputed, cell(&fixture, 3, (nozzle, from, to)));
        }
        for cells in [(0, 2), (2, 0), (0, 0), (1, 1), (2, 2)] {
            let cells = (nozzle, cells.0, cells.1);
            assert_eq!(cell(&recoloured, 3, cells), cell(&fixture, 3, cells));
        }
    }

    let before_solid = session.snapshot();
    let view = session
        .edit_filament_slots(colour(1, &["#aabbcc80"], false))
        .unwrap();
    assert_eq!(
        (
            view.slots[0].colour.as_str(),
            view.slots[0].colours.as_slice(),
            view.slots[0].gradient
        ),
        ("#AABBCC80", ["#AABBCC80".to_owned()].as_slice(), false)
    );
    let solid = matrix(&session);
    for nozzle in 0..NOZZLES {
        for cells in [(0, 1), (1, 0), (0, 2), (2, 0)] {
            let cells = (nozzle, cells.0, cells.1);
            assert_ne!(cell(&solid, 3, cells), cell(&recoloured, 3, cells));
        }
        for cells in [(1, 2), (2, 1)] {
            let cells = (nozzle, cells.0, cells.1);
            assert_eq!(cell(&solid, 3, cells), cell(&recoloured, 3, cells));
        }
    }
    let opaque = session
        .edit_filament_slots(colour(3, &["#0a0b0cff"], false))
        .unwrap();
    assert_eq!(opaque.slots[2].colours, ["#0A0B0C"]);

    // A snapshot holds no slot edit (`UndoRedo.cpp:937-981`): loading one leaves the recolours.
    let edited = matrix(&session);
    session.load_snapshot(&before_solid);
    let slots = session.filament_slots().slots;
    assert_eq!(slots[0].colour, "#AABBCC80");
    assert_eq!(slots[1].colours, ["#00C1AE", "#0055FF"]);
    assert_eq!(slots[2].colours, ["#0A0B0C"]);
    assert_eq!(matrix(&session), edited);
}

#[test]
fn a_saved_recolour_keeps_the_colour_keys_and_flush_matrix_when_reopened() {
    let mut session =
        PlaterSession::load(slots(&["#CF3020", "#307CC0", "#123456"], |_| {})).unwrap();
    session
        .edit_filament_slots(colour(2, &["#00C1AE", "#0055FF"], true))
        .unwrap();
    let view = session
        .edit_filament_slots(colour(1, &["#AABBCC80"], false))
        .unwrap();

    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let settings = saved_settings(saved.clone());
    assert_eq!(
        settings["filament_colour"],
        json!(["#AABBCC80", "#00C1AE", "#123456"])
    );
    assert_eq!(
        settings["filament_multi_colour"],
        json!(["#AABBCC80", "#00C1AE #0055FF", "#123456"])
    );
    assert_eq!(settings["filament_colour_type"], json!(["1", "0", "1"]));
    let reopened = PlaterSession::load(saved).unwrap();
    assert_eq!(
        reopened.filament_slots(),
        FilamentSlots {
            edited: false,
            ..view
        }
    );
    assert_eq!(matrix(&reopened), matrix(&session));
}

#[test]
fn recolouring_next_to_a_support_filament_keeps_the_transition_into_it() {
    let project = slots(&["#CF3020", "#307CC0"], |settings| {
        settings["filament_is_support"] = json!(["1", "0"]);
    });
    let mut session = PlaterSession::load(project).unwrap();
    let fixture = matrix(&session);
    session
        .edit_filament_slots(colour(2, &["#00C1AE"], false))
        .unwrap();
    let recoloured = matrix(&session);
    for nozzle in 0..NOZZLES {
        // Plater.cpp:7101-7125 writes the edited slot's transition only into a non-support slot.
        assert_eq!(
            cell(&recoloured, 2, (nozzle, 1, 0)),
            cell(&fixture, 2, (nozzle, 1, 0))
        );
        assert!(cell(&recoloured, 2, (nozzle, 0, 1)) >= 700.0);
    }
}

#[test]
fn a_selection_the_picker_cannot_produce_or_a_mixed_slot_is_rejected_without_change() {
    let project = slots(&["#CF3020", "#307CC0", "#123456"], |settings| {
        settings["filament_is_mixed"] = json!(["0", "0", "1"]);
        settings["filament_mixed_components"] = json!(["", "", "1,2"]);
        settings["filament_mixed_sublayer_ratios"] = json!(["", "", "1,1"]);
    });
    let mut session = PlaterSession::load(project).unwrap();
    let before = session.filament_slots();
    let eight = ["#000000"; 8];
    for edit in [
        colour(3, &["#00C1AE"], false),
        colour(0, &["#00C1AE"], false),
        colour(4, &["#00C1AE"], false),
        colour(1, &[], false),
        colour(1, &["#00C1AE", "#0055FF"], false),
        colour(1, &["#00C1AE"], true),
        colour(1, &eight, true),
        colour(1, &["#00C1A"], false),
        colour(1, &["red"], false),
        colour(1, &["#GGGGGG"], false),
        colour(1, &["00C1AE00"], false),
    ] {
        assert!(
            session.edit_filament_slots(edit.clone()).is_err(),
            "{edit:?}"
        );
        assert_eq!(session.filament_slots(), before);
    }
}
