//! A plate's filament order after a filament is deleted or added
//! (`docs/architecture/web-plate-filament-slot-edits.md`): Native slices the project saved after
//! the edit; Ares slices the session. The command line has no slot edit, so the order itself is
//! worked out from `PartPlate.cpp:5683-5752`.

use ares_core::{ConfigOverrides, FilamentSlotEdit, PlateSequences, PlaterSession};

use super::{OrcaRunner, assert_oracle_like_native, repo_root, rewrite_archive};

/// X2D, three PLA filaments, one object printed by each. The plate's own order is `1 2 3`, on the
/// first layer and on layers 2 to 6.
const THREE_FILAMENTS: &str =
    "tests/parity/filament-group-flush-mechanisms/x2d_pla_other_layers_ascending_custom_order.3mf";

/// The fixture with `first` as the plate's own first-layer order and Auto on the other layers. As in
/// `web/e2e/plateSequenceProject.ts`: the skip points are off, because the Type 1 tower return reads
/// an unset X with them (`GCode.cpp:1521-1538`), and the process and machine entries of
/// `different_settings_to_system` are set, so the command line keeps the project's values.
fn with_first_layer(first: &str) -> Vec<u8> {
    let input = std::fs::read(repo_root().join(THREE_FILAMENTS)).unwrap();
    rewrite_archive(&input, |name, text| match name {
        "Metadata/model_settings.config" => {
            let entry =
                |key: &str, value: &str| format!("<metadata key=\"{key}\" value=\"{value}\" />");
            let ranges = entry("other_layers_print_sequence", "2 6 1 2 3")
                + &entry("other_layers_print_sequence_nums", "1");
            let own = entry("first_layer_print_sequence", "1 2 3");
            assert!(text.contains(&ranges) && text.contains(&own));
            Some(
                text.replace(&ranges, "")
                    .replace(&own, &entry("first_layer_print_sequence", first)),
            )
        }
        "Metadata/project_settings.config" => {
            let mut settings: serde_json::Value = serde_json::from_str(text).unwrap();
            settings["prime_tower_skip_points"] = "0".into();
            settings["printer_notes"] = "A plate filament order fixture.".into();
            settings["different_settings_to_system"] =
                serde_json::json!(["prime_tower_skip_points", "", "", "", "printer_notes"]);
            for key in ["first_layer_print_sequence", "other_layers_print_sequence"] {
                settings[key] = serde_json::json!(["0"]);
            }
            settings["other_layers_print_sequence_nums"] = "0".into();
            Some(settings.to_string())
        }
        _ => None,
    })
}

/// The 0-based filaments in the order Native prints them on the first layer.
fn native_first_layer_tools(label: &str, project: Vec<u8>) -> Option<Vec<u32>> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let exported = runner
        .fixture_case(&format!("plater/{label}"), project)
        .unwrap();
    let case = runner.slice_selected_plate_case(&exported, 1).unwrap();
    let gcode = String::from_utf8(case.reference).unwrap();
    let mut tool = None;
    let mut tools = Vec::new();
    for line in gcode.split("; CHANGE_LAYER\n").take(2).flat_map(str::lines) {
        if let Some(id) = line
            .trim_start()
            .strip_prefix('T')
            .and_then(|id| id.split_whitespace().next()?.parse::<u32>().ok())
            .filter(|id| *id < 16)
        {
            tool = Some(id);
        }
        if line.starts_with("; start printing object") && tools.last() != tool.as_ref() {
            tools.extend(tool);
        }
    }
    Some(tools)
}

/// Native and Ares slice the saved project alike, and Native's first layer uses `tools`.
fn assert_saved_like_native(label: &str, session: &PlaterSession, tools: &[u32]) {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut reloaded = PlaterSession::load(saved.clone()).unwrap();
    assert_oracle_like_native(label, &mut reloaded, saved.clone(), 1);
    if let Some(native) = native_first_layer_tools(&format!("{label}-tools"), saved) {
        assert_eq!(native, tools);
    }
}

#[test]
fn a_deleted_filament_leaves_the_plates_order_like_native() {
    let mut session = PlaterSession::load(with_first_layer("1 2 3")).unwrap();
    session
        .set_plate_filament_sequences(
            0,
            PlateSequences {
                first_layer: vec![3, 1, 2],
                other_layers: Vec::new(),
            },
        )
        .unwrap();
    session
        .edit_filament_slots(FilamentSlotEdit::Delete { slot: 1 })
        .unwrap();
    // `3 1 2` without 1 is `2 1`: the former filament 3 still prints first.
    assert_saved_like_native("filament-order-delete", &session, &[1, 0]);
}

#[test]
fn a_filament_added_to_a_short_order_slices_like_native() {
    let mut session = PlaterSession::load(with_first_layer("3 1")).unwrap();
    session.edit_filament_slots(FilamentSlotEdit::Add).unwrap();
    assert_eq!(
        session.plate_filament_sequences(0).unwrap().first_layer,
        [3, 1, 3, 4]
    );
    // Filament 2 is used but not listed, so `std::sort` compares it as equal to every other one.
    // The insertion sort of 1, 2, 3 (three equal first-layer areas) then moves only 3, to the front.
    assert_saved_like_native("filament-order-duplicate", &session, &[2, 0, 1]);
}
