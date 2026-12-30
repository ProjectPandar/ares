#![cfg(target_os = "linux")]
use super::cli_app_config::Case;

#[test]
fn app_config_section_walk_matches_native_semantics() {
    let app = r#""app":{"preset_folder":"chosen"}"#;
    let valid = [
        ("models-null", format!(r#"{{{app},"models":null}}"#)),
        ("models-object", format!(r#"{{{app},"models":{{}}}}"#)),
        ("presets-null", format!(r#"{{{app},"presets":null}}"#)),
        ("presets-array", format!(r#"{{{app},"presets":[]}}"#)),
        (
            "presets-filaments-null",
            format!(r#"{{{app},"presets":{{"filaments":null}}}}"#),
        ),
        (
            "presets-filaments-string",
            format!(r#"{{{app},"presets":{{"filaments":"x"}}}}"#),
        ),
        ("calis-null", format!(r#"{{{app},"calis":null}}"#)),
        ("calis-scalar", format!(r#"{{{app},"calis":[5]}}"#)),
        (
            "calis-presets-null",
            format!(r#"{{{app},"calis":[{{"presets":null}}]}}"#),
        ),
        ("orca-null", format!(r#"{{{app},"orca_presets":null}}"#)),
        (
            "orca-objects",
            format!(r#"{{{app},"orca_presets":{{"x":{{"machine":"m","a":1}}}}}}"#),
        ),
        (
            "local-empty-array",
            format!(r#"{{{app},"local_machines":[]}}"#),
        ),
        (
            "local-scalar-value",
            format!(r#"{{{app},"local_machines":{{"a":5}}}}"#),
        ),
        (
            "local-machine-string-fields",
            format!(
                r#"{{{app},"local_machines":{{"a":{{"model_code":"m","printer_agent_id":"p","access_code":"c","ca_file":"ca.pem"}}}}}}"#
            ),
        ),
        ("unknown-scalar", format!(r#"{{{app},"extras":5}}"#)),
        (
            "unknown-fields",
            format!(r#"{{{app},"extras":{{"s":"v","b":true,"n":5}}}}"#),
        ),
        ("bom", format!("\u{feff}{{{app}}}")),
        (
            "calis-finished-bool",
            format!(r#"{{{app},"calis":[{{"cali_finished":true}}]}}"#),
        ),
        (
            "calis-finished-float",
            format!(r#"{{{app},"calis":[{{"cali_finished":1.5}}]}}"#),
        ),
        (
            "calis-finished-u64",
            format!(r#"{{{app},"calis":[{{"cali_finished":18446744073709551615}}]}}"#),
        ),
        (
            "flow-ratio-bool",
            format!(r#"{{{app},"calis":[{{"flow_ratio":true}}]}}"#),
        ),
        (
            "cache-type-bool",
            format!(r#"{{{app},"calis":[{{"cache_flow_rate_calibration_type":true}}]}}"#),
        ),
        (
            "cache-type-float",
            format!(r#"{{{app},"calis":[{{"cache_flow_rate_calibration_type":1.5}}]}}"#),
        ),
        (
            "tray-id-float",
            format!(
                r#"{{{app},"calis":[{{"presets":[{{"tray_id":1.5,"nozzle_diameter":0.4,"filament_id":"f","setting_id":"s","name":"n"}}]}}]}}"#
            ),
        ),
        (
            "tray-id-bool",
            format!(
                r#"{{{app},"calis":[{{"presets":[{{"tray_id":true,"nozzle_diameter":0.4,"filament_id":"f","setting_id":"s","name":"n"}}]}}]}}"#
            ),
        ),
        (
            "nozzle-bool",
            format!(
                r#"{{{app},"calis":[{{"presets":[{{"tray_id":1,"nozzle_diameter":true,"filament_id":"f","setting_id":"s","name":"n"}}]}}]}}"#
            ),
        ),
        (
            "extruder-bool",
            format!(
                r#"{{{app},"calis":[{{"presets":[{{"tray_id":1,"nozzle_diameter":0.4,"filament_id":"f","setting_id":"s","name":"n","extruder_id":true}}]}}]}}"#
            ),
        ),
        (
            "extruder-float",
            format!(
                r#"{{{app},"calis":[{{"presets":[{{"tray_id":1,"nozzle_diameter":0.4,"filament_id":"f","setting_id":"s","name":"n","extruder_id":1.5}}]}}]}}"#
            ),
        ),
    ];
    for (label, conf) in valid {
        Case::new(label, Some(&conf)).compare_export(true);
    }
    let invalid = [
        (
            "filament-presets",
            format!(r#"{{{app},"extras":{{"filament_presets":"x"}}}}"#),
        ),
        (
            "filament-colors",
            format!(r#"{{{app},"extras":{{"filament_colors":5}}}}"#),
        ),
        (
            "filament-multi-colors",
            format!(r#"{{{app},"extras":{{"filament_multi_colors":null}}}}"#),
        ),
        (
            "filament-color-types",
            format!(r#"{{{app},"extras":{{"filament_color_types":["a",5]}}}}"#),
        ),
        (
            "filaments-non-string",
            format!(r#"{{{app},"filaments":[5]}}"#),
        ),
        (
            "models-nozzle-array",
            format!(
                r#"{{{app},"models":[{{"vendor":"Creality","model":"Ender3","nozzle_diameter":["0.4","0.6"]}}]}}"#
            ),
        ),
        ("models-scalar", format!(r#"{{{app},"models":5}}"#)),
        ("presets-scalar", format!(r#"{{{app},"presets":5}}"#)),
        (
            "calis-dev-id",
            format!(r#"{{{app},"calis":[{{"dev_id":5}}]}}"#),
        ),
        (
            "calis-finished",
            format!(r#"{{{app},"calis":[{{"cali_finished":"x"}}]}}"#),
        ),
        (
            "calis-flow-ratio",
            format!(r#"{{{app},"calis":[{{"flow_ratio":"x"}}]}}"#),
        ),
        (
            "calis-cache-type",
            format!(r#"{{{app},"calis":[{{"cache_flow_rate_calibration_type":"x"}}]}}"#),
        ),
        (
            "calis-presets-empty",
            format!(r#"{{{app},"calis":[{{"presets":[{{}}]}}]}}"#),
        ),
        (
            "calis-presets-tray-id",
            format!(
                r#"{{{app},"calis":[{{"presets":[{{"tray_id":"x","nozzle_diameter":0.4,"filament_id":"f","setting_id":"s","name":"n"}}]}}]}}"#
            ),
        ),
        (
            "calis-presets-nozzle",
            format!(
                r#"{{{app},"calis":[{{"presets":[{{"tray_id":1,"nozzle_diameter":[0.4],"filament_id":"f","setting_id":"s","name":"n"}}]}}]}}"#
            ),
        ),
        (
            "calis-presets-filament-id",
            format!(
                r#"{{{app},"calis":[{{"presets":[{{"tray_id":1,"nozzle_diameter":0.4,"filament_id":5,"setting_id":"s","name":"n"}}]}}]}}"#
            ),
        ),
        (
            "calis-presets-setting-id",
            format!(
                r#"{{{app},"calis":[{{"presets":[{{"tray_id":1,"nozzle_diameter":0.4,"filament_id":"f","setting_id":5,"name":"n"}}]}}]}}"#
            ),
        ),
        (
            "calis-presets-name",
            format!(
                r#"{{{app},"calis":[{{"presets":[{{"tray_id":1,"nozzle_diameter":0.4,"filament_id":"f","setting_id":"s","name":5}}]}}]}}"#
            ),
        ),
        (
            "calis-presets-extruder-id",
            format!(
                r#"{{{app},"calis":[{{"presets":[{{"tray_id":1,"nozzle_diameter":0.4,"filament_id":"f","setting_id":"s","name":"n","extruder_id":"x"}}]}}]}}"#
            ),
        ),
        (
            "calis-presets-nozzle-volume",
            format!(
                r#"{{{app},"calis":[{{"presets":[{{"tray_id":1,"nozzle_diameter":0.4,"filament_id":"f","setting_id":"s","name":"n","nozzle_volume_type":"x"}}]}}]}}"#
            ),
        ),
        (
            "calis-presets-bed-type",
            format!(
                r#"{{{app},"calis":[{{"presets":[{{"tray_id":1,"nozzle_diameter":0.4,"filament_id":"f","setting_id":"s","name":"n","bed_type":"x"}}]}}]}}"#
            ),
        ),
        (
            "calis-presets-nozzle-pos",
            format!(
                r#"{{{app},"calis":[{{"presets":[{{"tray_id":1,"nozzle_diameter":0.4,"filament_id":"f","setting_id":"s","name":"n","nozzle_pos_id":"x"}}]}}]}}"#
            ),
        ),
        (
            "calis-presets-nozzle-sn",
            format!(
                r#"{{{app},"calis":[{{"presets":[{{"tray_id":1,"nozzle_diameter":0.4,"filament_id":"f","setting_id":"s","name":"n","nozzle_sn":5}}]}}]}}"#
            ),
        ),
        (
            "local-dev-name",
            format!(r#"{{{app},"local_machines":{{"a":{{"dev_name":5}}}}}}"#),
        ),
        (
            "local-dev-ip",
            format!(r#"{{{app},"local_machines":{{"a":{{"dev_ip":5}}}}}}"#),
        ),
        (
            "local-printer-type",
            format!(r#"{{{app},"local_machines":{{"a":{{"printer_type":5}}}}}}"#),
        ),
        (
            "local-printer-agent",
            format!(r#"{{{app},"local_machines":{{"a":{{"printer_agent_id":5}}}}}}"#),
        ),
        (
            "local-access-code",
            format!(r#"{{{app},"local_machines":{{"a":{{"access_code":5}}}}}}"#),
        ),
        (
            "local-model-code-number",
            format!(r#"{{{app},"local_machines":{{"a":{{"model_code":5}}}}}}"#),
        ),
        (
            "local-model-code-bool",
            format!(r#"{{{app},"local_machines":{{"a":{{"model_code":true}}}}}}"#),
        ),
        (
            "local-model-code-null",
            format!(r#"{{{app},"local_machines":{{"a":{{"model_code":null}}}}}}"#),
        ),
        (
            "local-model-code-list",
            format!(r#"{{{app},"local_machines":{{"a":{{"model_code":["m"]}}}}}}"#),
        ),
        (
            "local-ca-file-number",
            format!(r#"{{{app},"local_machines":{{"a":{{"ca_file":5}}}}}}"#),
        ),
        (
            "local-ca-file-bool",
            format!(r#"{{{app},"local_machines":{{"a":{{"ca_file":false}}}}}}"#),
        ),
        (
            "local-ca-file-null",
            format!(r#"{{{app},"local_machines":{{"a":{{"ca_file":null}}}}}}"#),
        ),
        (
            "local-ca-file-list",
            format!(r#"{{{app},"local_machines":{{"a":{{"ca_file":["ca.pem"]}}}}}}"#),
        ),
        (
            "local-model-code-first",
            format!(r#"{{{app},"local_machines":{{"a":{{"model_code":5,"ca_file":"ca.pem"}}}}}}"#),
        ),
        (
            "local-ca-file-second",
            format!(r#"{{{app},"local_machines":{{"a":{{"model_code":"m","ca_file":5}}}}}}"#),
        ),
        (
            "local-both-keys-wrong",
            format!(r#"{{{app},"local_machines":{{"a":{{"ca_file":false,"model_code":5}}}}}}"#),
        ),
        ("local-scalar", format!(r#"{{{app},"local_machines":5}}"#)),
        (
            "orca-machine",
            format!(r#"{{{app},"orca_presets":[{{"machine":5}}]}}"#),
        ),
    ];
    for (label, conf) in invalid {
        Case::new(label, Some(&conf)).compare_export(false);
    }
}

#[test]
fn app_config_deep_nesting_matches_native() {
    let app = r#""app":{"preset_folder":"chosen"}"#;
    let nested_array = |depth: usize| format!("{}1{}", "[".repeat(depth), "]".repeat(depth));
    let nested_object =
        |depth: usize| format!("{}1{}", r#"{"a":"#.repeat(depth), "}".repeat(depth));
    for (label, conf) in [
        (
            "deep-array-150",
            format!(r#"{{{app},"extras":{{"deep":{}}}}}"#, nested_array(150)),
        ),
        (
            "deep-array-500",
            format!(r#"{{{app},"extras":{{"deep":{}}}}}"#, nested_array(500)),
        ),
        (
            "deep-array-2000",
            format!(r#"{{{app},"extras":{{"deep":{}}}}}"#, nested_array(2000)),
        ),
        (
            "deep-object-150",
            format!(r#"{{{app},"extras":{{"deep":{}}}}}"#, nested_object(150)),
        ),
        (
            "deep-object-500",
            format!(r#"{{{app},"extras":{{"deep":{}}}}}"#, nested_object(500)),
        ),
        (
            "deep-orca-preset-200",
            format!(
                r#"{{{app},"orca_presets":[{{"machine":"m","nested":{}}}]}}"#,
                nested_array(200)
            ),
        ),
    ] {
        Case::new(label, Some(&conf)).compare_export(true);
    }
    let broken_deep = format!(
        r#"{{{app},"extras":{{"deep":{}1{}}}}}"#,
        "[".repeat(200),
        "]".repeat(199)
    );
    Case::new("deep-array-broken-200", Some(&broken_deep)).compare_export(false);
}
