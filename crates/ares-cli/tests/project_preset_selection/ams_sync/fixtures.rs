use serde_json::{Value, json};

pub const PLA: &str = "Generic PLA";
pub const PETG: &str = "Generic PETG";
pub const ABS: &str = "Generic ABS";
pub const USER: &str = "User PLA";
pub const SINGLE: &str = "Fixture Single";
pub const DUAL: &str = "Fixture Dual";
pub const TOOL: &str = "Fixture Toolchanger";
pub const PROCESS: &str = "Fixture Process";

pub fn catalog() -> Value {
    catalog_with(
        &[
            filament(PLA, "PLA", "pla"),
            filament(PETG, "PETG", "petg"),
            filament(ABS, "ABS", "abs"),
        ],
        &[user(USER, PLA, json!({}))],
    )
}

pub fn catalog_with(filaments: &[Value], users: &[Value]) -> Value {
    let mut vendor = json!({"id": "Fixture", "index": {
        "name": "Fixture", "version": "02.05.00.00", "machine_model_list": [],
        "machine_list": [], "filament_list": [], "process_list": []
    }, "files": {}});
    add(
        &mut vendor,
        profile("process", PROCESS, json!({"layer_height": "0.2"})),
    );
    for (name, tech, nozzles, shared) in [
        (SINGLE, "FFF", vec!["0.4"], "1"),
        (DUAL, "FFF", vec!["0.4", "0.4"], "1"),
        (TOOL, "FFF", vec!["0.4", "0.4"], "0"),
    ] {
        add(
            &mut vendor,
            profile(
                "machine_model",
                name,
                json!({
                    "model_id": name, "nozzle_diameter": "0.4", "machine_tech": tech, "family": "Fixture",
                    "url": "", "bed_model": "", "bed_texture": "", "default_materials": ""
                }),
            ),
        );
        add(
            &mut vendor,
            profile(
                "machine",
                name,
                json!({
                    "printer_technology": tech, "printer_model": name, "printer_variant": "0.4",
                    "nozzle_diameter": nozzles, "single_extruder_multi_material": shared,
                }),
            ),
        );
    }
    for filament in filaments {
        add(&mut vendor, filament.clone());
    }
    json!({"vendors": [vendor], "imports": [{"profiles": users}]})
}

fn add(vendor: &mut Value, record: Value) {
    let kind = record["type"].as_str().unwrap();
    let path = format!("{kind}/{}.json", vendor["files"].as_object().unwrap().len());
    vendor["index"][format!("{kind}_list")]
        .as_array_mut()
        .unwrap()
        .push(json!({"name": record["name"], "sub_path": path}));
    vendor["files"][path] = record;
}

fn profile(kind: &str, name: &str, fields: Value) -> Value {
    let mut record = json!({
        "type": kind, "name": name, "from": "system", "instantiation": "true", "version": "02.05.00.00"
    });
    record
        .as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    record
}

pub fn filament(name: &str, kind: &str, id: &str) -> Value {
    profile(
        "filament",
        name,
        json!({
            "filament_id": id, "filament_type": [kind], "filament_diameter": ["1.75"],
        }),
    )
}

pub fn user(name: &str, parent: &str, fields: Value) -> Value {
    let mut record = profile("filament", name, fields);
    record["from"] = json!("user");
    record["inherits"] = json!(parent);
    record
}

pub fn state(filaments: &[&str], nozzles: usize) -> Value {
    let n = filaments.len();
    let volumes = [13, 29].repeat(n);
    // ConfigOptionVector::resize cannot grow an empty stored multi-colour option.
    let mut multi: Vec<_> = (0..n).map(|i| format!("#{i:06X}  #FFFFFF")).collect();
    if multi.is_empty() {
        multi.push(String::new());
    }
    json!({
        "filaments": filaments,
        "filament_colour": (0..n).map(|i| format!("#{i:06X}")).collect::<Vec<_>>(),
        "filament_multi_colour": multi,
        "filament_colour_type": vec!["6";n],
        "filament_map": vec![2;n], "filament_nozzle_map": vec![3;n], "filament_volume_map": vec![1;n],
        "support_filament": 3, "support_interface_filament": 4,
        "flush_multiplier": vec![0.4;nozzles],
        "flush_volumes_vector": volumes,
        "flush_volumes_matrix": (0..nozzles*n*n).collect::<Vec<_>>(),
    })
}

pub fn tray(key: i32, id: &str, kind: &str, colour: &str) -> (i32, Value) {
    (
        key,
        json!({
            "filament_id": id, "tag_uid": format!("tag-{key}"), "ams_id": key.to_string(), "slot_id": "0",
            "filament_type": kind, "tray_name": format!("Fixture {key}"), "filament_colour": colour,
            "filament_colour_type": "2", "filament_multi_colour": [], "filament_exist": false,
            "filament_slot_placeholder": false, "filament_is_support": false,
        }),
    )
}

pub fn empty(key: i32, placeholder: bool) -> (i32, Value) {
    let (key, mut item) = tray(key, "", "", "");
    item["filament_slot_placeholder"] = json!(placeholder);
    (key, item)
}

pub fn reference(key: i32) -> Value {
    json!({"ams_id": key.to_string(), "slot_id": "0"})
}

pub fn request(printer: &str, state: Value, trays: Vec<(i32, Value)>, mode: Value) -> Value {
    json!({
        "printer": printer, "process": PROCESS, "installed_filaments": [PLA], "state": state,
        "trays": trays.into_iter().map(|(key, tray)| (key.to_string(), tray)).collect::<serde_json::Map<_, _>>(),
        "mode": mode,
    })
}

pub fn overwrite() -> Value {
    json!({"kind": "overwrite"})
}

pub fn mapped(mapping: Value, append_unmapped: bool) -> Value {
    json!({"kind": "mapped", "mapping": mapping, "append_unmapped": append_unmapped})
}

pub fn colour_only(mapping: Value) -> Value {
    json!({"kind": "colour_only", "mapping": mapping})
}
