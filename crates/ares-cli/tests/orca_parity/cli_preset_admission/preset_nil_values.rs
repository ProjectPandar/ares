use serde_json::json;

use super::preset_json_reader::{
    FILAMENT, FILAMENT_PARENT, MACHINE, PROCESS, PROCESS_PARENT, PresetCase,
};

#[test]
fn non_nullable_nil_values_fail_before_resolution_like_native() {
    let cases = [
        (
            "process-floats",
            "process",
            PROCESS_PARENT,
            "slow_down_layer_time",
            false,
        ),
        (
            "process-floats-or-percents-nullable",
            "process",
            PROCESS_PARENT,
            "bridge_acceleration",
            true,
        ),
        (
            "process-enums",
            "process",
            PROCESS_PARENT,
            "overhang_fan_threshold",
            false,
        ),
        (
            "filament-ints",
            "filament",
            FILAMENT_PARENT,
            "nozzle_temperature",
            false,
        ),
        (
            "filament-floats-nullable",
            "filament",
            FILAMENT_PARENT,
            "filament_retraction_length",
            true,
        ),
        (
            "filament-enums-nullable",
            "filament",
            FILAMENT_PARENT,
            "filament_z_hop_types",
            true,
        ),
        (
            "process-bools-nullable",
            "process",
            PROCESS_PARENT,
            "long_retractions_when_ec",
            true,
        ),
    ];
    for (label, kind, parent, key, success) in cases {
        let case = PresetCase::new(&format!("nil-{label}"));
        let mut fields = json!({
            "type": kind,
            "inherits": parent,
            "instantiation": "true"
        });
        fields[key] = json!(["nil"]);
        let odd = case.write_user(&format!("{kind}/Odd.json"), fields);
        let machine = case.system(MACHINE);
        let process = case.system(PROCESS);
        let filament = case.system(FILAMENT);
        if kind == "process" {
            case.compare(&[machine, odd], &[filament], success);
        } else {
            case.compare(&[machine, process], &[odd], success);
        }
    }

    let neighbor = PresetCase::new("nil-neighbor");
    neighbor.write_raw(
        "filament/BadNil.json",
        json!({
            "type": "filament",
            "from": "User",
            "version": "2.5.0.0",
            "name": "BadNil",
            "inherits": FILAMENT_PARENT,
            "instantiation": "true",
            "nozzle_temperature": ["nil"]
        })
        .to_string()
        .as_bytes(),
    );
    let main = neighbor.write_user(
        "filament/MainF.json",
        json!({
            "type": "filament",
            "inherits": FILAMENT_PARENT,
            "instantiation": "true",
            "nozzle_temperature": ["211"]
        }),
    );
    neighbor.compare(
        &[neighbor.system(MACHINE), neighbor.system(PROCESS)],
        &[main],
        true,
    );
}
