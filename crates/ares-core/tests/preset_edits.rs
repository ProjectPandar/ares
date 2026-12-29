//! Named preset drafts (`PresetBundle::full_fff_config` edited copy): an edit of preset A applies to
//! every slot that selected A and leaves slots using another preset unchanged.

use ares_core::{
    ConfigOverrides, GuiProfileSliceRequest, PresetEdit, ProfileKind, ProfileSliceRequest,
    profile_settings,
};
use serde_json::{Value, json};

fn catalog() -> String {
    let machine = json!({
        "type": "machine", "name": "Bambu Lab X1 Carbon 0.4 nozzle", "from": "system",
        "instantiation": "true", "printer_model": "Bambu Lab X1 Carbon", "printer_variant": "0.4",
        "single_extruder_multi_material": "1", "nozzle_diameter": [0.4],
        "printable_area": ["0x0", "256x0", "256x256", "0x256"],
        "bbl_use_printhost": "0"
    });
    let process = json!({
        "type": "process", "name": "0.20mm Standard @BBL X1C", "from": "system",
        "instantiation": "true", "enable_prime_tower": "0", "layer_height": "0.2", "outer_wall_speed": ["100"], "brim_ears": "0"
    });
    let filament = |name: &str, temperature: &str| {
        json!({
            "type": "filament", "name": name, "from": "system",
            "instantiation": "true", "filament_diameter": [1.75],
            "nozzle_temperature": [temperature]
        })
    };
    let vendor = json!({
        "id": "Acme",
        "index": {
            "name": "Acme",
            "machine_model_list": [{"name": "Bambu Lab X1 Carbon", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "machine.json"}],
            "process_list": [{"sub_path": "process.json"}],
            "filament_list": [{"sub_path": "filament.json"}, {"sub_path": "filament2.json"}]
        },
        "files": {
            "model.json": {"name": "Bambu Lab X1 Carbon", "nozzle_diameter": "0.4"},
            "machine.json": machine,
            "process.json": process,
            "filament.json": filament("First PLA", "200"),
            "filament2.json": filament("Second PLA", "215")
        }
    });
    let catalog = json!({"vendors": [vendor], "imports": []});
    catalog.to_string()
}

fn stl() -> Vec<u8> {
    b"solid square\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0.2\nvertex 0 1 0.2\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 0 -1 0.2\nvertex 1 0 0.2\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex -1 0 0.2\nvertex 0 -1 0.2\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 0 1 0.2\nvertex -1 0 0.2\nendloop\nendfacet\nendsolid square".to_vec()
}

#[tokio::test]
async fn edit_of_named_filament_preset_changes_only_its_slots() {
    let catalog_json = catalog();
    let selection = json!({
        "machine": "Bambu Lab X1 Carbon 0.4 nozzle",
        "process": "0.20mm Standard @BBL X1C",
        "filaments": ["First PLA", "Second PLA", "First PLA"]
    })
    .to_string();
    let edit = ConfigOverrides::from_json(br#"{"nozzle_temperature":["230"]}"#).unwrap();
    let overrides = ConfigOverrides::default().with_preset_edits(vec![PresetEdit {
        kind: ProfileKind::Filament,
        name: "First PLA".to_owned(),
        overrides: edit,
    }]);
    let request = ProfileSliceRequest {
        filename: "cube.stl",
        catalog_json: &catalog_json,
        selection_json: &selection,
        plate: None,
        overrides: &overrides,
        placement: ares_core::Placement::Center,
    };
    let settings = profile_settings(stl(), GuiProfileSliceRequest(request))
        .await
        .unwrap();
    let settings = serde_json::to_value(settings).unwrap();
    let temperatures: Vec<&str> = settings["nozzle_temperature"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap())
        .collect();
    assert_eq!(temperatures, ["230", "215", "230"]);

    let single = json!({
        "machine": "Bambu Lab X1 Carbon 0.4 nozzle",
        "process": "0.20mm Standard @BBL X1C",
        "filaments": ["First PLA"]
    })
    .to_string();
    let request = ProfileSliceRequest {
        selection_json: &single,
        ..request
    };
    let settings = profile_settings(stl(), GuiProfileSliceRequest(request))
        .await
        .unwrap();
    let settings = serde_json::to_value(settings).unwrap();
    assert_eq!(settings["nozzle_temperature"], json!(["230"]));
}

fn _assert_value(_: Value) {}

async fn gui_settings(
    catalog_json: &str,
    selection_json: &str,
    edit: ConfigOverrides,
    kind: ProfileKind,
    name: &str,
) -> Value {
    let overrides = ConfigOverrides::default().with_preset_edits(vec![PresetEdit {
        kind,
        name: name.to_owned(),
        overrides: edit,
    }]);
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename: "cube.stl",
        catalog_json,
        selection_json,
        plate: None,
        overrides: &overrides,
        placement: ares_core::Placement::Center,
    });
    serde_json::to_value(profile_settings(stl(), request).await.unwrap()).unwrap()
}

#[tokio::test]
async fn explicit_route_edits_a_nullable_list_in_a_process_preset() {
    let catalog_json = catalog();
    let selection = json!({
        "machine": "Bambu Lab X1 Carbon 0.4 nozzle",
        "process": "0.20mm Standard @BBL X1C",
        "filaments": ["First PLA"]
    })
    .to_string();
    let edit = ConfigOverrides::from_json(br#"{"outer_wall_speed":["120"]}"#).unwrap();
    let settings = gui_settings(
        &catalog_json,
        &selection,
        edit,
        ProfileKind::Process,
        "0.20mm Standard @BBL X1C",
    )
    .await;
    assert_eq!(settings["outer_wall_speed"], json!(["120"]));
    let different = settings["different_settings_to_system"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap())
        .collect::<Vec<_>>();
    assert!(
        different
            .iter()
            .any(|entry| entry.contains("outer_wall_speed")),
        "{different:?}"
    );
}

#[tokio::test]
async fn explicit_route_edits_a_non_nullable_list_in_a_filament_preset() {
    let catalog_json = catalog();
    let selection = json!({
        "machine": "Bambu Lab X1 Carbon 0.4 nozzle",
        "process": "0.20mm Standard @BBL X1C",
        "filaments": ["First PLA"]
    })
    .to_string();
    let edit = ConfigOverrides::from_json(br#"{"nozzle_temperature":["235"]}"#).unwrap();
    let settings = gui_settings(
        &catalog_json,
        &selection,
        edit,
        ProfileKind::Filament,
        "First PLA",
    )
    .await;
    assert_eq!(settings["nozzle_temperature"], json!(["235"]));
    let different = settings["different_settings_to_system"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap())
        .collect::<Vec<_>>();
    assert!(
        different
            .iter()
            .any(|entry| entry.contains("nozzle_temperature")),
        "{different:?}"
    );
}

#[tokio::test]
async fn explicit_route_holds_an_edited_non_default_process_option() {
    let catalog_json = catalog();
    let selection = json!({
        "machine": "Bambu Lab X1 Carbon 0.4 nozzle",
        "process": "0.20mm Standard @BBL X1C",
        "filaments": ["First PLA"]
    })
    .to_string();
    let edit = ConfigOverrides::from_json(br#"{"bbl_use_printhost":"1"}"#).unwrap();
    let settings = gui_settings(
        &catalog_json,
        &selection,
        edit,
        ProfileKind::Machine,
        "Bambu Lab X1 Carbon 0.4 nozzle",
    )
    .await;
    assert_eq!(settings["bbl_use_printhost"], json!("1"));
    let different = settings["different_settings_to_system"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap())
        .collect::<Vec<_>>();
    assert!(
        different
            .iter()
            .any(|entry| entry.contains("bbl_use_printhost")),
        "{different:?}"
    );
}
