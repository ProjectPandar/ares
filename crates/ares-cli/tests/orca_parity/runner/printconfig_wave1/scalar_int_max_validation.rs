use serde_json::json;

use super::{OrcaRunner, ProjectPatch, mutate_control_3mf, normalized_result_json, run_both};

fn stderr_lines(bytes: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

#[test]
fn embedded_scalar_int_max_reports_range_validation_error() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let set_wall_loops = |ps: &mut serde_json::Map<String, serde_json::Value>| {
        ps.insert("wall_loops".to_owned(), json!("2147483647"));
    };
    let input = mutate_control_3mf(ProjectPatch {
        project_settings: Some(&set_wall_loops),
        ..Default::default()
    });
    let (native, ares) = run_both(&runner, "s2-embedded-int-max", &input, |input, out| {
        vec![
            "--outputdir".to_owned(),
            out.to_str().unwrap().to_owned(),
            "--export-settings".to_owned(),
            out.join("exported.json").to_str().unwrap().to_owned(),
            input.to_str().unwrap().to_owned(),
        ]
    });
    assert_eq!(native.output.status.code(), Some(238));
    assert_eq!(ares.output.status.code(), native.output.status.code());
    assert_eq!(
        stderr_lines(&ares.output.stderr),
        stderr_lines(&native.output.stderr),
    );
    assert_eq!(
        normalized_result_json(&ares.out_dir),
        normalized_result_json(&native.out_dir),
    );
}

#[test]
fn cli_scalar_int_max_reports_range_validation_error() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = mutate_control_3mf(ProjectPatch::default());
    let (native, ares) = run_both(&runner, "s2-cli-int-max", &input, |input, out| {
        vec![
            "--wall-loops".to_owned(),
            "2147483647".to_owned(),
            "--outputdir".to_owned(),
            out.to_str().unwrap().to_owned(),
            "--export-settings".to_owned(),
            out.join("exported.json").to_str().unwrap().to_owned(),
            input.to_str().unwrap().to_owned(),
        ]
    });
    assert_eq!(native.output.status.code(), Some(254));
    assert_eq!(ares.output.status.code(), native.output.status.code());
    assert_eq!(
        stderr_lines(&ares.output.stderr),
        stderr_lines(&native.output.stderr),
    );
    assert_eq!(
        normalized_result_json(&ares.out_dir),
        normalized_result_json(&native.out_dir),
    );
}
