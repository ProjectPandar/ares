use std::fs;

use serde_json::json;

use super::{OrcaRunner, ProjectPatch, mutate_control_3mf, normalized_result_json, run_both};

fn assert_slice_parity(label: &str, patch: ProjectPatch<'_>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = mutate_control_3mf(patch);
    let (native, ares) = run_both(&runner, label, &input, |input, out| {
        vec![
            "--outputdir".to_owned(),
            out.to_str().unwrap().to_owned(),
            "--slice".to_owned(),
            "1".to_owned(),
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
    let native_gcode = fs::read(native.out_dir.join("plate_1.gcode")).unwrap();
    let ares_gcode = fs::read(ares.out_dir.join("plate_1.gcode")).unwrap();
    if let Err(diff) =
        crate::golden::compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
    {
        panic!("G-code mismatch for {label}: {diff}");
    }
}

#[test]
fn object_negative_bottom_shell_layers_matches_native() {
    assert_slice_parity(
        "s7-obj-neg-bottom-shell",
        ProjectPatch {
            object_metadata: &[("bottom_shell_layers", "-1")],
            ..Default::default()
        },
    );
}

#[test]
fn object_negative_wall_loops_classic_matches_native() {
    assert_slice_parity(
        "s7-obj-neg-wall-loops-classic",
        ProjectPatch {
            object_metadata: &[("wall_loops", "-1")],
            ..Default::default()
        },
    );
}

#[test]
fn part_negative_wall_loops_classic_matches_native() {
    assert_slice_parity(
        "s7-part-neg-wall-loops-classic",
        ProjectPatch {
            part_metadata: &[("wall_loops", "-1")],
            ..Default::default()
        },
    );
}

#[test]
fn object_negative_wall_loops_arachne_matches_native() {
    let set_arachne = |ps: &mut serde_json::Map<String, serde_json::Value>| {
        ps.insert("wall_generator".to_owned(), json!("arachne"));
    };
    assert_slice_parity(
        "s7-obj-neg-wall-loops-arachne",
        ProjectPatch {
            project_settings: Some(&set_arachne),
            object_metadata: &[("wall_loops", "-1")],
            ..Default::default()
        },
    );
}
