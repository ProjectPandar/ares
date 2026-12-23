//! `docs/architecture/web-plate-filament-slot-edits.md`. Expected values are worked out from
//! `PartPlate.cpp:5683-5752` (orders) and `:5883-5954` (maps), for three filaments before the edit.

use std::io::{Cursor, Read, Write};

use ares_core::{ConfigOverrides, FilamentSlotEdit, LayerSequence, PlateSequences, PlaterSession};
use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const TWO_TOOLS: &[u8] =
    include_bytes!("../../../tests/parity/type2-tower-entry-z/j1-two-tools.3mf");
const PLATE: &str = r#"<metadata key="plater_id" value="1" />"#;

const ADD: FilamentSlotEdit = FilamentSlotEdit::Add;
const DELETE_1: FilamentSlotEdit = FilamentSlotEdit::Delete { slot: 1 };
const DELETE_2: FilamentSlotEdit = FilamentSlotEdit::Delete { slot: 2 };
const MERGE_1_INTO_3: FilamentSlotEdit = FilamentSlotEdit::Merge {
    source: 1,
    target: 3,
    confirmed: false,
};

/// Three filaments on an SEMM printer; `plate` is added to the plate's metadata and `project` to
/// the project config.
fn project(plate: &str, project: &[(&str, Value)]) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(TWO_TOOLS)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut text = String::new();
        match name.as_str() {
            "Metadata/project_settings.config" => {
                member.read_to_string(&mut text).unwrap();
                let mut settings: Value = serde_json::from_str(&text).unwrap();
                settings["single_extruder_multi_material"] = json!("1");
                settings["filament_colour"] = json!(["#CF3020", "#307CC0", "#123456"]);
                settings["filament_settings_id"] =
                    json!(["Snapmaker J1 PLA", "Snapmaker J1 PLA", "Snapmaker J1 PLA"]);
                settings["filament_self_index"] = json!(["1", "1", "2", "2", "3", "3"]);
                for (key, value) in project {
                    settings[*key] = value.clone();
                }
                text = settings.to_string();
            }
            "Metadata/model_settings.config" => {
                member.read_to_string(&mut text).unwrap();
                assert!(text.contains(PLATE));
                text = text.replace(PLATE, &format!("{PLATE}{plate}"));
            }
            _ => {
                output.raw_copy_file(member).unwrap();
                continue;
            }
        }
        output
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        output.write_all(text.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn metadata(entries: &[(&str, &str)]) -> String {
    entries
        .iter()
        .map(|(key, value)| format!(r#"<metadata key="{key}" value="{value}"/>"#))
        .collect()
}

fn list(ids: &[i32]) -> String {
    ids.iter().map(i32::to_string).collect::<Vec<_>>().join(" ")
}

fn orders(first: &[i32], others: &[&[i32]]) -> PlateSequences {
    PlateSequences {
        first_layer: first.to_vec(),
        other_layers: others
            .iter()
            .zip([(2, 6), (7, 9)])
            .map(|(order, (begin, end))| LayerSequence {
                begin,
                end,
                order: order.to_vec(),
            })
            .collect(),
    }
}

/// `sequences` as the file holds them, on the plate's metadata.
fn loaded(sequences: &PlateSequences) -> PlaterSession {
    let ranges = sequences
        .other_layers
        .iter()
        .map(|range| format!("{} {} {}", range.begin, range.end, list(&range.order)))
        .collect::<Vec<_>>();
    let plate = metadata(&[
        ("first_layer_print_sequence", &list(&sequences.first_layer)),
        ("other_layers_print_sequence", &ranges.join(" ")),
        (
            "other_layers_print_sequence_nums",
            &ranges.len().to_string(),
        ),
    ]);
    PlaterSession::load(project(&plate, &[])).unwrap()
}

/// `sequences` set in the plate's dialog.
fn dialog(sequences: &PlateSequences) -> PlaterSession {
    let mut session = PlaterSession::load(project("", &[])).unwrap();
    session
        .set_plate_filament_sequences(0, sequences.clone())
        .unwrap();
    session
}

fn saved_text(session: &PlaterSession, member: &str) -> String {
    let bytes = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut text = String::new();
    ZipArchive::new(Cursor::new(bytes))
        .unwrap()
        .by_name(member)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

/// The values of the first plate's `key` entries in the saved project.
fn saved(session: &PlaterSession, key: &str) -> Vec<String> {
    let text = saved_text(session, "Metadata/model_settings.config");
    let plate = text.split("<plate>").nth(1).unwrap();
    plate
        .split(&format!(r#"key="{key}" value=""#))
        .skip(1)
        .map(|rest| rest[..rest.find('"').unwrap()].to_owned())
        .collect()
}

/// Name, order before, edit, first layer after, range after.
type OrderCase = (
    &'static str,
    &'static [i32],
    FilamentSlotEdit,
    &'static [i32],
    &'static [i32],
);

#[test]
fn slot_edits_update_a_plates_filament_orders() {
    let cases: [OrderCase; 9] = [
        ("add", &[3, 1, 2], ADD, &[3, 1, 2, 4], &[3, 1, 2, 4]),
        ("delete 1", &[3, 1, 2], DELETE_1, &[2, 1], &[2, 1]),
        ("delete 2", &[3, 1, 2], DELETE_2, &[2, 1], &[2, 1]),
        ("merge", &[3, 1, 2], MERGE_1_INTO_3, &[2, 1], &[2, 1]),
        // The fill starts at the order's length: size 2 of 4 adds 3 and 4.
        ("short add", &[3, 1], ADD, &[3, 1, 3, 4], &[3, 1, 3, 4]),
        ("short delete", &[3, 1], DELETE_1, &[2], &[2]),
        // Above 4 filaments: 5 and 6 go. Only a range is then filled from size 3 to 4.
        ("long add", &[5, 6, 1, 2, 3], ADD, &[1, 2, 3], &[1, 2, 3, 4]),
        (
            "long to four",
            &[5, 1, 2, 3, 4],
            ADD,
            &[1, 2, 3, 4],
            &[1, 2, 3, 4],
        ),
        (
            "long delete",
            &[4, 1, 2, 3],
            DELETE_1,
            &[3, 1, 2],
            &[3, 1, 2],
        ),
    ];
    for (name, before, edit, first, other) in cases {
        let before = orders(before, &[before]);
        let expected = orders(first, &[other]);
        for (route, mut session) in [("loaded", loaded(&before)), ("dialog", dialog(&before))] {
            let label = format!("{route} {name}");
            assert_eq!(
                session.plate_filament_sequences(0).unwrap(),
                before,
                "{label}"
            );
            session.edit_filament_slots(edit.clone()).unwrap();
            assert_eq!(
                session.plate_filament_sequences(0).unwrap(),
                expected,
                "{label}"
            );
            assert_eq!(
                saved(&session, "first_layer_print_sequence"),
                [list(first)],
                "{label}"
            );
            assert_eq!(
                saved(&session, "other_layers_print_sequence"),
                [format!("2 6 {}", list(other))],
                "{label}"
            );
        }
    }
}

#[test]
fn slot_edits_reach_every_range_and_every_plate_and_keep_an_automatic_first_layer() {
    // `PartPlate.cpp:5711`, `:5746`: a first layer that starts with 0 is left alone.
    let before = orders(&[0, 3, 1], &[&[3, 1, 2], &[2, 3, 1]]);
    let expected = orders(&[0, 3, 1], &[&[2, 1], &[1, 2]]);
    for mut session in [loaded(&before), dialog(&before)] {
        session.add_plate().unwrap();
        session
            .set_plate_filament_sequences(1, orders(&[2, 3, 1], &[]))
            .unwrap();
        session.edit_filament_slots(DELETE_1).unwrap();
        assert_eq!(session.plate_filament_sequences(0).unwrap(), expected);
        assert_eq!(
            session.plate_filament_sequences(1).unwrap(),
            orders(&[1, 2], &[])
        );
    }
}

#[test]
fn a_mixed_filament_keeps_its_place_in_a_dialogs_order() {
    let mixed = project(
        "",
        &[
            ("filament_is_mixed", json!(["0", "0", "1"])),
            ("filament_mixed_components", json!(["", "", "1,2"])),
            ("filament_mixed_sublayer_ratios", json!(["", "", "1,1"])),
        ],
    );
    let mut session = PlaterSession::load(mixed).unwrap();
    session
        .set_plate_filament_sequences(0, orders(&[3, 1, 2], &[&[1, 3, 2]]))
        .unwrap();
    session
        .set_plate_filament_grouping(0, "Manual", Some(vec![1, 1, 2]))
        .unwrap();
    // The new filament 3 pushes the mixed one to 4 (web-physical-filament-slots.md).
    session.edit_filament_slots(ADD).unwrap();
    assert_eq!(
        session.plate_filament_sequences(0).unwrap(),
        orders(&[4, 1, 2, 3], &[&[1, 4, 2, 3]])
    );
    let grouping = session.plate_filament_grouping(0).unwrap().grouping;
    assert_eq!(grouping.maps, Some(vec![1, 1, 1, 2]));

    // A new mixed filament is the last one: `Plater.cpp:5130-5131` appends it.
    let mut session = dialog(&orders(&[3, 1, 2], &[&[1, 3, 2]]));
    session
        .edit_filament_slots(FilamentSlotEdit::AddMixed {
            components: [1, 2],
            ratios: [50, 50],
        })
        .unwrap();
    assert_eq!(
        session.plate_filament_sequences(0).unwrap(),
        orders(&[3, 1, 2, 4], &[&[1, 3, 2, 4]])
    );
}

#[test]
fn slot_edits_update_a_plates_filament_grouping() {
    let cases: [(&[i32], FilamentSlotEdit, &[i32]); 5] = [
        (&[2, 1, 1], ADD, &[2, 1, 1, 1]),
        (&[2, 1, 1], DELETE_1, &[1, 1]),
        (&[2, 1, 1], MERGE_1_INTO_3, &[1, 1]),
        // `set_filament_count` fills a short map up to four entries, and cuts a long one.
        (&[2], ADD, &[2, 1, 1, 1]),
        (&[1, 2, 2, 2, 2], ADD, &[1, 2, 2, 2]),
    ];
    for (before, edit, after) in cases {
        let plate = metadata(&[
            ("filament_map_mode", "Manual"),
            ("filament_maps", &list(before)),
        ]);
        let loaded = PlaterSession::load(project(&plate, &[])).unwrap();
        let mut dialog = PlaterSession::load(project("", &[])).unwrap();
        dialog
            .set_plate_filament_grouping(0, "Manual", Some(before.to_vec()))
            .unwrap();
        for (route, mut session) in [("loaded", loaded), ("dialog", dialog)] {
            let label = format!("{route} {before:?} {edit:?}");
            session.edit_filament_slots(edit.clone()).unwrap();
            let grouping = session.plate_filament_grouping(0).unwrap().grouping;
            assert_eq!(grouping.mode, "Manual", "{label}");
            assert_eq!(grouping.maps.as_deref(), Some(after), "{label}");
            assert_eq!(saved(&session, "filament_maps"), [list(after)], "{label}");
        }
    }
}

#[test]
fn slot_edits_update_a_loaded_plates_volume_map() {
    // `PartPlate.cpp:5914-5927`: a new filament takes the first extruder's type, Hybrid as Standard.
    for (nozzle, edit, after) in [
        ("Standard", ADD, "1 0 1 0"),
        ("Hybrid", ADD, "1 0 1 0"),
        ("High Flow", ADD, "1 0 1 1"),
        ("High Flow", DELETE_1, "0 1"),
    ] {
        let plate = metadata(&[
            ("filament_map_mode", "Manual"),
            ("filament_maps", "1 1 1"),
            ("filament_volume_maps", "1 0 1"),
        ]);
        let input = project(&plate, &[("nozzle_volume_type", json!([nozzle]))]);
        let mut session = PlaterSession::load(input).unwrap();
        session.edit_filament_slots(edit.clone()).unwrap();
        assert_eq!(
            saved(&session, "filament_volume_maps"),
            [after],
            "{nozzle} {edit:?}"
        );
    }
}

#[test]
fn undo_puts_a_plates_order_and_grouping_back_as_saved() {
    let before = orders(&[3, 1, 2], &[&[3, 1, 2]]);
    let mut session = dialog(&before);
    session
        .set_plate_filament_grouping(0, "Manual", Some(vec![2, 1, 1]))
        .unwrap();
    let snapshot = session.snapshot();
    session.edit_filament_slots(DELETE_1).unwrap();
    assert_eq!(
        session.plate_filament_sequences(0).unwrap(),
        orders(&[2, 1], &[&[2, 1]])
    );
    session.load_snapshot(&snapshot);
    assert_eq!(session.plate_filament_sequences(0).unwrap(), before);
    let grouping = session.plate_filament_grouping(0).unwrap().grouping;
    assert_eq!(grouping.maps, Some(vec![2, 1, 1]));
}

#[test]
fn slot_edits_leave_the_project_configs_orders_alone() {
    for edit in [ADD, DELETE_1, MERGE_1_INTO_3] {
        let input = project(
            "",
            &[
                ("first_layer_print_sequence", json!(["3", "1", "2"])),
                (
                    "other_layers_print_sequence",
                    json!(["2", "6", "3", "1", "2"]),
                ),
                ("other_layers_print_sequence_nums", json!("1")),
            ],
        );
        let mut session = PlaterSession::load(input).unwrap();
        session.edit_filament_slots(edit.clone()).unwrap();
        let ids = |values: &ares_core::OrcaInts| values.0.iter().map(|id| id.0).collect::<Vec<_>>();
        let print = &session.project().settings().project.print;
        assert_eq!(
            ids(&print.first_layer_print_sequence),
            [3, 1, 2],
            "{edit:?}"
        );
        assert_eq!(
            ids(&print.other_layers_print_sequence),
            [2, 6, 3, 1, 2],
            "{edit:?}"
        );
    }
}

/// The process, each filament and the printer have an entry each (`PresetBundle.cpp:5655-5840`).
#[test]
fn slot_edits_keep_each_presets_entry_in_the_saved_preset_lists() {
    /// Holds only the filaments.
    const CONDITIONS: &str = "compatible_process_expression_group";
    let lists = [
        "different_settings_to_system",
        "inherits_group",
        "compatible_machine_expression_group",
    ];
    // The loader drops anything but option names from the first list.
    let [one, two, three] = ["filament_cost", "filament_density", "filament_notes"];
    let all = |filaments: &[&str]| json!([&["wall_loops"], filaments, &["printer_notes"]].concat());
    let mut keys = lists.map(|key| (key, all(&[one, two, three]))).to_vec();
    keys.push((CONDITIONS, json!([one, two, three])));
    for (edit, filaments) in [
        (ADD, vec![one, two, three, three]),
        (DELETE_1, vec![two, three]),
        (MERGE_1_INTO_3, vec![two, three]),
    ] {
        let mut session = PlaterSession::load(project("", &keys)).unwrap();
        session.edit_filament_slots(edit.clone()).unwrap();
        let text = saved_text(&session, "Metadata/project_settings.config");
        let settings: Value = text.parse().unwrap();
        for key in lists {
            assert_eq!(settings[key], all(&filaments), "{edit:?} {key}");
        }
        assert_eq!(settings[CONDITIONS], json!(filaments), "{edit:?}");
    }
}
