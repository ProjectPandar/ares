//! `PresetCollection::get_edited_preset` (`Preset.hpp:765`) is a complete copy of the selected preset, so an
//! unsaved edit changes that one option and nothing the preset inherits or its file still names the old way.

use ares_core::{
    ConfigOverrides, GenerationMetadata, GuiProfileSliceRequest, Placement, PlaterSession,
    PresetEdit, ProfileKind, ProfileSliceRequest, SlicerContext, slice_plater_with_profiles,
};
use serde_json::{Value, json};

use super::{OrcaRunner, vendor};

const CUBE: &[u8] = include_bytes!("../../../../../../tests/parity/cube10.stl");
const USER_ABS: &str = "My ABS";

struct Selection {
    machine: &'static str,
    process: &'static str,
    filament: &'static str,
}

const X1C: Selection = Selection {
    machine: "Bambu Lab X1 Carbon 0.4 nozzle",
    process: "0.20mm Standard @BBL X1C",
    filament: "Bambu ABS @BBL X1C",
};

async fn gcode(
    catalog: &str,
    (selection, project): (&Selection, &str),
    edits: Vec<PresetEdit>,
) -> Vec<String> {
    let mut session = PlaterSession::load_model_file(CUBE, "cube10.stl").unwrap();
    let overrides = ConfigOverrides::from_json(project.as_bytes())
        .unwrap()
        .with_preset_edits(edits);
    let selection_json = json!({
        "machine": selection.machine, "process": selection.process, "filaments": [selection.filament]
    })
    .to_string();
    let output = slice_plater_with_profiles(
        &mut session,
        GuiProfileSliceRequest(ProfileSliceRequest {
            filename: "cube10.stl",
            catalog_json: catalog,
            selection_json: &selection_json,
            plate: None,
            overrides: &overrides,
            placement: Placement::Center,
        }),
        false,
        GenerationMetadata::deterministic(2026, 12, 31, 0, 0, 0),
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    String::from_utf8_lossy(&output.gcode)
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Every line of the G-code but the edited option's `own` and the list of changed options.
fn others<'a>(lines: &'a [String], own: &str) -> Vec<&'a String> {
    lines
        .iter()
        .filter(|line| {
            !line.starts_with(own) && !line.starts_with("; different_settings_to_system = ")
        })
        .collect()
}

async fn assert_only_own_option(
    catalog: &str,
    (selection, project): (&Selection, &str),
    edits: &[&(ProfileKind, &str, Value)],
) {
    let saved = gcode(catalog, (selection, project), Vec::new()).await;
    for (kind, key, value) in edits {
        let name = match kind {
            ProfileKind::Machine => selection.machine,
            ProfileKind::Process => selection.process,
            ProfileKind::Filament => selection.filament,
        };
        let edit = PresetEdit {
            kind: *kind,
            name: name.to_owned(),
            overrides: ConfigOverrides::from_json(json!({ *key: value }).to_string().as_bytes())
                .unwrap(),
        };
        let edited = gcode(catalog, (selection, project), vec![edit]).await;
        let own = format!("; {key} = ");
        assert!(
            edited
                .iter()
                .any(|line| line.starts_with(&own) && line.ends_with("edited")),
            "{name}: {key} is not in the G-code"
        );
        let (saved, edited) = (others(&saved, &own), others(&edited, &own));
        let first = saved
            .iter()
            .zip(&edited)
            .find(|(saved, edited)| saved != edited);
        assert!(
            first.is_none() && saved.len() == edited.len(),
            "{name} {project}: the edit of {key} also changed {first:?}"
        );
    }
}

#[tokio::test]
async fn an_unsaved_edit_changes_only_its_own_option() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let profiles = super::super::repo_root().join("OrcaSlicer/resources/profiles");
    let catalog = json!({
        "vendors": [
            vendor(&profiles, "OrcaFilamentLibrary"),
            vendor(&profiles, "BBL"),
            vendor(&profiles, "MagicMaker"),
        ],
        "imports": [{"profiles": [{
            "type": "filament", "name": USER_ABS, "inherits": X1C.filament,
            "from": "user", "instantiation": "true", "filament_cost": ["11"]
        }]}],
    })
    .to_string();
    let process = (ProfileKind::Process, "notes", json!("edited"));
    let printer = (ProfileKind::Machine, "printer_notes", json!("edited"));
    let filament = (ProfileKind::Filament, "filament_notes", json!(["edited"]));
    let h2d = Selection {
        machine: "Bambu Lab H2D 0.4 nozzle",
        process: "0.20mm Standard @BBL H2D",
        filament: "Bambu ABS @BBL H2D",
    };
    let a1 = Selection {
        machine: "Bambu Lab A1 0.4 nozzle",
        process: "0.20mm Standard @BBL A1",
        filament: "Bambu PLA Basic @BBL A1",
    };
    let user = Selection {
        filament: USER_ABS,
        ..X1C
    };
    // Its process file still says `"enable_arc_fitting": "0"`.
    let old_name = Selection {
        machine: "MM slb 0.4 nozzle",
        process: "0.10mm Fine @MM slb",
        filament: "Generic PLA @System",
    };
    for (selection, edits) in [
        (X1C, vec![&process, &printer, &filament]),
        (h2d, vec![&printer, &filament]),
        (a1, vec![&printer]),
        (user, vec![&filament]),
        (old_name, vec![&process]),
    ] {
        // Without an override the composed values are sliced as they are, with one they are read
        // again from the settings.
        for project in ["{}", r#"{"curr_bed_type":"Textured PEI Plate"}"#] {
            assert_only_own_option(&catalog, (&selection, project), &edits).await;
        }
    }
}
