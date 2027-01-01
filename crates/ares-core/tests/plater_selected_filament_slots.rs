//! A caller's selection that takes over the session's edited filament slots, as OrcaSlicer keeps
//! one list of filament presets and one project config (`PresetBundle.cpp:4465-4560`), and a
//! printer choice that replaces them (`update_selections`, `:4147-4250`).

use std::io::{Cursor, Read};

use ares_core::{
    ConfigOverrides, FilamentSlotEdit, GuiProfileSliceRequest, Placement, PlaterSession,
    ProfileSliceRequest,
};
use serde_json::{Map, Value, json};
use zip::ZipArchive;

fn catalog() -> String {
    let filament = |name: &str, density: &str| {
        json!({"type": "filament", "name": name, "from": "system", "instantiation": "true",
            "filament_density": [density]})
    };
    let mut petg = filament("Acme PETG", "1.27");
    petg["filament_retraction_length"] = json!(["1.2"]);
    petg["filament_notes"] = json!(["dry it first"]);
    json!({"vendors": [{
        "id": "Acme",
        "index": {
            "name": "Acme",
            "machine_model_list": [{"name": "Acme MM", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "printer.json"}],
            "process_list": [{"sub_path": "process.json"}],
            "filament_list": [{"sub_path": "pla.json"}, {"sub_path": "petg.json"}]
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
            "pla.json": filament("Acme PLA", "1.24"),
            "petg.json": petg
        }
    }], "imports": []})
    .to_string()
}

/// The page's selection: the filament presets by slot and the project config sent as overrides.
#[derive(Clone)]
struct Selection {
    filaments: Vec<String>,
    project: Map<String, Value>,
}

impl Selection {
    fn new(filaments: &[&str], project: &Value) -> Self {
        Self {
            filaments: filaments.iter().map(|&name| name.to_owned()).collect(),
            project: project.as_object().unwrap().clone(),
        }
    }

    /// The selection with the slots the session composes, as `export_selections` stores them.
    fn taking_over(&self, session: &PlaterSession) -> Self {
        let stored = self.with(|request| {
            session
                .flushing_volumes_with_profiles(request)
                .unwrap()
                .stored
        });
        let mut project = serde_json::to_value(&stored).unwrap();
        let project = project.as_object_mut().unwrap();
        project.remove("filaments");
        Self {
            filaments: stored.filaments,
            project: project
                .iter()
                .map(|(key, values)| {
                    let tokens = values.as_array().unwrap().iter().map(|value| match value {
                        Value::String(text) => text.clone(),
                        Value::Bool(flag) => u8::from(*flag).to_string(),
                        number => number.as_f64().unwrap().to_string(),
                    });
                    (key.clone(), tokens.collect())
                })
                .collect(),
        }
    }

    fn with<T>(&self, work: impl FnOnce(GuiProfileSliceRequest<'_>) -> T) -> T {
        let selection =
            json!({"machine": "Acme MM", "process": "Standard", "filaments": self.filaments})
                .to_string();
        let overrides =
            ConfigOverrides::from_json(&serde_json::to_vec(&self.project).unwrap()).unwrap();
        work(GuiProfileSliceRequest(ProfileSliceRequest {
            filename: "cube10.stl",
            catalog_json: &catalog(),
            selection_json: &selection,
            plate: None,
            overrides: &overrides,
            placement: Placement::None,
        }))
    }

    fn open(&self) -> PlaterSession {
        self.with(|request| PlaterSession::load_empty_with_profiles(request))
            .unwrap()
    }

    fn save(&self, session: &PlaterSession) -> Vec<u8> {
        self.with(|request| session.save_project_with_profiles(request))
            .unwrap()
    }

    /// Save Project's `project_settings.config` without the device vectors, which follow the
    /// presets of a selection and not the slot edits made over it.
    fn saved(&self, session: &PlaterSession) -> Value {
        let mut archive = ZipArchive::new(Cursor::new(self.save(session))).unwrap();
        let mut member = archive.by_name("Metadata/project_settings.config").unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        config.retain(|key, _| !key.starts_with("filament_dev_"));
        Value::Object(config)
    }
}

fn three_slots() -> Selection {
    Selection::new(
        &["Acme PLA", "Acme PETG", "Acme PLA"],
        &json!({
            "filament_colour": ["#CF3020", "#307CC0", "#00C1AE"],
            "filament_multi_colour": ["#CF3020", "#307CC0", "#00C1AE"],
            "filament_colour_type": ["1", "1", "1"],
            "flush_volumes_matrix": ["0", "205", "229", "211", "0", "237", "241", "253", "0"],
            "flush_volumes_vector": ["140", "140", "140", "140", "140", "140"],
            "flush_multiplier": ["0.3"]
        }),
    )
}

const MIX: FilamentSlotEdit = FilamentSlotEdit::AddMixed {
    components: [1, 2],
    ratios: [40, 60],
};

// Every edit changes the one list of filament presets and the one project config, so the selection
// that holds the edited slots composes the project the edits made.
#[test]
fn a_selection_that_took_over_the_slots_composes_the_edited_project() {
    let colour = |slot, colours: &[&str]| FilamentSlotEdit::Colour {
        slot,
        colours: colours.iter().map(|&colour| colour.to_owned()).collect(),
        gradient: colours.len() > 1,
    };
    let cases = [
        ("add", vec![FilamentSlotEdit::Add]),
        ("delete", vec![FilamentSlotEdit::Delete { slot: 1 }]),
        (
            "merge",
            vec![FilamentSlotEdit::Merge {
                source: 2,
                target: 1,
                confirmed: false,
            }],
        ),
        ("colour", vec![colour(2, &["#F4E2C1"])]),
        ("gradient", vec![colour(3, &["#F4E2C1", "#ED1C24"])]),
        (
            "flush",
            vec![FilamentSlotEdit::Flush {
                matrices: vec![vec![
                    0.0, 100.0, 110.0, 120.0, 0.0, 130.0, 140.0, 150.0, 0.0,
                ]],
                multipliers: vec![0.5],
            }],
        ),
        ("mixed", vec![MIX]),
        (
            "mixed, delete, add",
            vec![
                MIX,
                FilamentSlotEdit::Delete { slot: 3 },
                FilamentSlotEdit::Add,
            ],
        ),
    ];
    for (name, edits) in cases {
        let selection = three_slots();
        let mut session = selection.open();
        for edit in edits {
            session.edit_filament_slots(edit).unwrap();
        }
        let edited = selection.saved(&session);

        let selection = selection.taking_over(&session);
        session
            .edit_filament_slots(FilamentSlotEdit::TakenOver)
            .unwrap();
        assert_eq!(selection.saved(&session), edited, "{name}");
    }
}

// A pick after a taken-over edit is one preset name of the edited list (`set_filament_preset`).
#[test]
fn a_filament_picked_after_a_slot_edit_changes_that_slot_only() {
    let selection = three_slots();
    let mut session = selection.open();
    session
        .edit_filament_slots(FilamentSlotEdit::Delete { slot: 1 })
        .unwrap();
    let mut selection = selection.taking_over(&session);
    session
        .edit_filament_slots(FilamentSlotEdit::TakenOver)
        .unwrap();
    selection.filaments[1] = "Acme PETG".to_owned();
    let saved = selection.saved(&session);
    assert_eq!(
        saved["filament_settings_id"],
        json!(["Acme PETG", "Acme PETG"])
    );
    assert_eq!(saved["filament_colour"], json!(["#307CC0", "#00C1AE"]));
    assert_eq!(saved["filament_density"], json!(["1.27", "1.27"]));
}

// A selection with fewer slots than the edits were made on is refused instead of ending the engine.
#[test]
fn slot_edits_that_do_not_fit_a_selection_are_refused() {
    let one_slot = Selection::new(&["Acme PLA"], &json!({"filament_colour": ["#112233"]}));
    for edit in [
        FilamentSlotEdit::Add,
        FilamentSlotEdit::Delete { slot: 3 },
        MIX,
    ] {
        let mut session = three_slots().open();
        session.edit_filament_slots(edit).unwrap();
        let error = one_slot
            .with(|request| session.save_project_with_profiles(request))
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "The filament slot edits do not fit the selected presets"
        );
    }
}

// `update_selections` loads the chosen printer's slots; the opened project's own come back with
// its presets.
#[test]
fn the_opened_projects_slot_edits_wait_while_other_presets_are_selected() {
    let project = three_slots();
    let mut session = project.open();
    session.edit_filament_slots(FilamentSlotEdit::Add).unwrap();
    let edited = project.saved(&session);

    session
        .edit_filament_slots(FilamentSlotEdit::LeaveProject)
        .unwrap();
    let one_slot = Selection::new(&["Acme PETG"], &json!({"filament_colour": ["#112233"]}));
    assert_eq!(
        one_slot.saved(&session)["filament_colour"],
        json!(["#112233"])
    );

    session
        .edit_filament_slots(FilamentSlotEdit::ReturnToProject)
        .unwrap();
    assert_eq!(project.saved(&session), edited);
}

// `full_fff_config` joins the values of the selected presets (`PresetBundle.cpp:5924-6069`), so a
// selection composes the same config over an opened project as over an empty one.
#[test]
fn selected_filaments_replace_every_filament_value_of_the_opened_project() {
    let project = three_slots();
    let mut opened = PlaterSession::load(project.save(&project.open())).unwrap();
    opened
        .edit_filament_slots(FilamentSlotEdit::LeaveProject)
        .unwrap();
    for (filaments, colours) in [
        (&["Acme PLA"][..], json!(["#112233"])),
        (&["Acme PLA", "Acme PETG"], json!(["#112233", "#445566"])),
        (
            &["Acme PETG", "Acme PLA", "Acme PLA"],
            json!(["#112233", "#445566", "#778899"]),
        ),
    ] {
        let selection = Selection::new(filaments, &json!({"filament_colour": colours}));
        let empty = selection.open();
        let selection = selection.taking_over(&empty);
        // The places of the prime towers belong to the plates of each project.
        let [opened, empty] = [&opened, &empty].map(|session| {
            let mut saved = selection.saved(session);
            let config = saved.as_object_mut().unwrap();
            config.retain(|key, _| key != "wipe_tower_x" && key != "wipe_tower_y");
            saved
        });
        assert_eq!(opened, empty, "{filaments:?}");
    }
}
