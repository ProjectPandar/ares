//! Every slot of a new project prints with the values of its own filament. A shipped preset has the
//! variants of the last file of its chain that names them (`PresetBundle.cpp:8140-8183`), and
//! `filament_self_index` numbers them all per slot (`PresetBundle.cpp:5636-5679`).

use std::{collections::BTreeMap, fs};

use ares_core::{
    ConfigOverrides, GenerationMetadata, GuiProfileSliceRequest, Placement, PlaterSession,
    ProfileSliceRequest, SlicerContext, slice_plater_with_profiles,
};
use serde_json::{Value, json};

use super::{OrcaRunner, native_user_presets, vendor};

const USER_ABS: &str = "My ABS";

struct Case {
    vendor: &'static str,
    machine: &'static str,
    process: &'static str,
    filaments: &'static [&'static str],
}

const CASES: [Case; 5] = [
    Case {
        vendor: "BBL",
        machine: "Bambu Lab X1 Carbon 0.4 nozzle",
        process: "0.20mm Standard @BBL X1C",
        filaments: &[
            "Bambu PLA Basic @BBL X1C",
            "Bambu PETG HF @BBL X1C",
            "Bambu ABS @BBL X1C",
            "Bambu PLA Matte @BBL X1C",
        ],
    },
    Case {
        vendor: "BBL",
        machine: "Bambu Lab H2D 0.4 nozzle",
        process: "0.20mm Standard @BBL H2D",
        filaments: &[
            "Bambu PLA Basic @BBL H2D",
            "Bambu PETG HF @BBL H2D 0.4 nozzle",
            "Bambu ABS @BBL H2D",
            "Bambu PLA Matte @BBL H2D",
        ],
    },
    // A user preset lays its values over its parent's variants instead.
    Case {
        vendor: "BBL",
        machine: "Bambu Lab X1 Carbon 0.4 nozzle",
        process: "0.20mm Standard @BBL X1C",
        filaments: &[
            "Bambu PLA Basic @BBL X1C",
            USER_ABS,
            "Bambu PETG HF @BBL X1C",
        ],
    },
    // The printer's only nozzles are "High Flow": the library preset's second variant.
    Case {
        vendor: "Vivedino",
        machine: "Xplorer Dual Gantry 0.4 nozzle",
        process: "0.20mm Standard @Xplorer 0.4",
        filaments: &["Generic PLA @System", "Generic ABS @System"],
    },
    // "Bowden": the library preset's fourth variant.
    Case {
        vendor: "Geeetech",
        machine: "Geeetech Mizar 0.4 nozzle",
        process: "0.20mm Standard @Geeetech common",
        filaments: &["Generic PLA @System"],
    },
];

/// The G-code's config lines of the options that have a value per filament variant.
fn variant_lines(gcode: &[u8]) -> BTreeMap<String, String> {
    String::from_utf8_lossy(gcode)
        .lines()
        .filter_map(|line| line.strip_prefix("; ")?.split_once(" = "))
        .filter(|(key, _)| ares_core::filament_options_with_variant().contains(key))
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect()
}

fn differing(
    machine: &str,
    overrides: &str,
    (expected, actual): (&BTreeMap<String, String>, &BTreeMap<String, String>),
) -> Vec<String> {
    let mut lines = Vec::new();
    for (key, value) in expected {
        let actual = actual.get(key);
        if actual != Some(value) {
            lines.push(format!(
                "{machine} {overrides} {key}: {actual:?}, OrcaSlicer {value:?}"
            ));
        }
    }
    lines
}

async fn ares_lines(
    session: &mut PlaterSession,
    (catalog, selection): (&Value, &Value),
    overrides: &str,
) -> BTreeMap<String, String> {
    let output = slice_plater_with_profiles(
        session,
        GuiProfileSliceRequest(ProfileSliceRequest {
            filename: "cube10.stl",
            catalog_json: &catalog.to_string(),
            selection_json: &selection.to_string(),
            plate: None,
            overrides: &ConfigOverrides::from_json(overrides.as_bytes()).unwrap(),
            placement: Placement::None,
        }),
        false,
        GenerationMetadata::deterministic(2026, 12, 31, 0, 0, 0),
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    variant_lines(&output.gcode)
}

#[tokio::test]
async fn every_slot_of_a_new_project_has_the_values_of_its_own_filament() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let profiles = super::super::repo_root().join("OrcaSlicer/resources/profiles");
    let input = super::placed_cube(include_bytes!("../../../../../../tests/parity/cube10.stl"));
    let input_path = runner.work.join("cube10.stl");
    fs::write(&input_path, &input).unwrap();
    let mut differences = Vec::new();
    for (index, case) in CASES.iter().enumerate() {
        let catalog = json!({
            "vendors": [vendor(&profiles, "OrcaFilamentLibrary"), vendor(&profiles, case.vendor)],
            "imports": [{"profiles": [{
                "type": "filament", "name": USER_ABS, "inherits": "Bambu ABS @BBL X1C",
                "from": "user", "instantiation": "true", "nozzle_temperature": ["262", "263"]
            }]}],
        });
        let selection = json!({
            "machine": case.machine, "process": case.process, "filaments": case.filaments,
        });
        let work = runner.work.join(format!("presets-{index}"));
        fs::create_dir(&work).unwrap();
        let expected = variant_lines(&native_user_presets::slice_stl(
            &runner,
            &native_user_presets::resolved(&work, &profiles, &catalog, &selection),
            &input_path,
            &format!("native-{index}"),
            &json!({"curr_bed_type": "Textured PEI Plate"}),
        ));
        assert!(expected.contains_key("nozzle_temperature"));

        let mut session = PlaterSession::load_model_file(&input, "cube10.stl").unwrap();
        // The page always sends the plate type; without any override the typed values are taken.
        for overrides in ["{}", r#"{"curr_bed_type":"Textured PEI Plate"}"#] {
            let actual = ares_lines(&mut session, (&catalog, &selection), overrides).await;
            differences.extend(differing(case.machine, overrides, (&expected, &actual)));
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
