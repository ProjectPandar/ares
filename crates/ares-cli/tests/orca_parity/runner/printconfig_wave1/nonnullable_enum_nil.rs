use std::fs;

use serde_json::{Value, json};

use super::{OrcaRunner, ProjectPatch, mutate_control_3mf, normalized_result_json, run_both};

fn assert_export_settings_parity(label: &str, values: Value) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let patch_ps = |ps: &mut serde_json::Map<String, Value>| {
        ps.insert("z_hop_types".to_owned(), values.clone());
    };
    let input = mutate_control_3mf(ProjectPatch {
        project_settings: Some(&patch_ps),
        ..Default::default()
    });
    let (native, ares) = run_both(&runner, label, &input, |input, out| {
        vec![
            "--outputdir".to_owned(),
            out.to_str().unwrap().to_owned(),
            "--export-settings".to_owned(),
            out.join("exported.json").to_str().unwrap().to_owned(),
            input.to_str().unwrap().to_owned(),
        ]
    });
    assert_eq!(
        native.output.status.code(),
        Some(0),
        "native failed for {label}: {}",
        String::from_utf8_lossy(&native.output.stderr)
    );
    assert_eq!(
        ares.output.status.code(),
        native.output.status.code(),
        "exit code mismatch for {label}:\nNative stderr:\n{}\nAres stderr:\n{}",
        String::from_utf8_lossy(&native.output.stderr),
        String::from_utf8_lossy(&ares.output.stderr),
    );
    assert_eq!(
        normalized_result_json(&ares.out_dir),
        normalized_result_json(&native.out_dir),
        "result.json mismatch for {label}"
    );
    let native_json: Value =
        serde_json::from_slice(&fs::read(native.out_dir.join("exported.json")).unwrap()).unwrap();
    let ares_json: Value =
        serde_json::from_slice(&fs::read(ares.out_dir.join("exported.json")).unwrap()).unwrap();
    assert_eq!(
        ares_json, native_json,
        "exported settings mismatch for {label}"
    );
}

#[test]
fn nonnullable_enum_vector_leading_nil_aborts_embedded_load_like_native() {
    assert_export_settings_parity("s3-enum-vec-leading-nil", json!(["nil"]));
}

#[test]
fn nonnullable_enum_vector_mid_nil_keeps_prefix_like_native() {
    assert_export_settings_parity("s3-enum-vec-mid-nil", json!(["Normal Lift", "nil"]));
}
