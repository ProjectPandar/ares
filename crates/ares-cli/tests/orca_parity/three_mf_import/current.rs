use serde_json::json;

pub(super) fn catalog() -> String {
    json!({"vendors": [{
        "id": "SyntheticCurrent",
        "index": {"name": "SyntheticCurrent",
            "machine_model_list": [{"name": "SyntheticCube", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "machine.json"}],
            "process_list": [{"sub_path": "process.json"}], "filament_list": [{"sub_path": "filament.json"}]},
        "files": {
            "model.json": {"type": "machine_model", "name": "SyntheticCube", "nozzle_diameter": "0.4", "printer_technology": "FFF"},
            "machine.json": {"type": "machine", "name": "current-machine", "from": "system",
                "instantiation": "true", "printer_model": "SyntheticCube", "printer_variant": "0.4",
                "nozzle_diameter": [0.4], "layer_change_gcode": "G92 E0", "printable_area": ["0x0", "256x0", "256x256", "0x256"]},
            "process.json": {"type": "process", "name": "current-process", "from": "system",
                "instantiation": "true", "layer_height": "0.27"},
            "filament.json": {"type": "filament", "name": "current-filament", "from": "system",
                "instantiation": "true", "filament_diameter": [1.75]}
        }
    }], "imports": []}).to_string()
}

pub(super) const SELECTION: &str =
    r#"{"machine":"current-machine","process":"current-process","filaments":["current-filament"]}"#;
