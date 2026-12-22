//! Shared Native-first whole-slice parity for 3MF import compatibility fixtures.
use super::{OrcaRunner, cache_identity, stages};
use serde_json::{Value, json};
use std::{fs, path::Path};

pub(crate) fn run_slice_parity(runner: &OrcaRunner, fixture_name: &str, cases: &[(&str, &str)]) {
    let fixtures = super::repo_root().join("tests/parity").join(fixture_name);
    let manifest: Value =
        serde_json::from_slice(&fs::read(fixtures.join("manifest.json")).unwrap()).unwrap();
    let native: Vec<Value> = cases
        .iter()
        .map(|(label, case)| native_case(runner, &fixtures, &manifest, fixture_name, (label, case)))
        .collect();
    for (index, reference) in native.iter().enumerate() {
        for earlier in &native[..index] {
            if earlier["case"] == reference["case"] {
                assert_eq!(
                    earlier["native_normalized_sha256"], reference["native_normalized_sha256"],
                    "Native fresh repeat neutrality for {fixture_name}/{}",
                    reference["case"]
                );
            }
        }
    }
    for reference in &native {
        public_case(runner, &fixtures, fixture_name, reference);
    }
}

fn native_case(
    runner: &OrcaRunner,
    fixtures: &Path,
    manifest: &Value,
    fixture_name: &str,
    (label, case): (&str, &str),
) -> Value {
    let directory = runner.work.join(format!("{fixture_name}-native-{label}"));
    fs::create_dir_all(&directory).unwrap();
    let input = fs::read(fixtures.join(format!("{case}.3mf"))).unwrap();
    let digest = cache_identity::raw_digest(&input);
    assert_eq!(digest, manifest["sha256"][format!("{case}.3mf")]);
    let input_path = directory.join("input.3mf");
    fs::write(&input_path, &input).unwrap();
    stages::run(
        runner.bin(),
        [
            "--slice".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
            directory.to_str().unwrap().to_owned(),
            input_path.to_str().unwrap().to_owned(),
        ],
        stages::Stage::Slice,
        &directory,
    )
    .unwrap();
    let output = fs::read(directory.join("plate_1.gcode")).unwrap();
    assert!(
        std::str::from_utf8(&output)
            .unwrap()
            .lines()
            .any(|line| line == "; CONFIG_BLOCK_END"),
        "complete Native footer for {fixture_name}/{label}"
    );
    let normalized =
        crate::golden::normalize_one_generator_line(&output, crate::golden::GeneratorKind::Orca)
            .unwrap();
    json!({
        "label": label,
        "case": case,
        "input_sha256": digest,
        "native_path": directory.join("plate_1.gcode"),
        "native_sha256": cache_identity::raw_digest(&output),
        "native_normalized_sha256": cache_identity::raw_digest(&normalized),
        "native_commands": directory,
    })
}

fn public_case(runner: &OrcaRunner, fixtures: &Path, fixture_name: &str, native: &Value) {
    let case = native["case"].as_str().unwrap();
    let label = native["label"].as_str().unwrap();
    let directory = runner.work.join(format!("{fixture_name}-public-{label}"));
    fs::create_dir_all(&directory).unwrap();
    let input = fs::read(fixtures.join(format!("{case}.3mf"))).unwrap();
    assert_eq!(cache_identity::raw_digest(&input), native["input_sha256"]);
    let input_path = directory.join("input.3mf");
    fs::write(&input_path, &input).unwrap();
    let native_bytes = fs::read(native["native_path"].as_str().unwrap()).unwrap();
    let cli = crate::runner::application::cli_command()
        .args(["slice", "-o"])
        .arg(directory.join("cli.gcode"))
        .arg(&input_path)
        .output()
        .unwrap();
    fs::write(directory.join("cli.stdout"), &cli.stdout).unwrap();
    fs::write(directory.join("cli.stderr"), &cli.stderr).unwrap();
    let api = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(crate::runner::application::slice_project_plate_validated(
            &input,
            ares_core::GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            None,
            &ares_core::ConfigOverrides::default(),
            ares_core::SlicerContext::new(0),
        ));
    assert!(
        cli.status.success(),
        "target CLI slicing failed for {fixture_name}/{label}: {}",
        String::from_utf8_lossy(&cli.stderr)
    );
    let api = api.unwrap_or_else(|error| {
        panic!("target API slicing failed for {fixture_name}/{label}: {error}")
    });
    fs::write(directory.join("api.gcode"), &api).unwrap();
    let cli_bytes = fs::read(directory.join("cli.gcode")).unwrap();
    assert_eq!(
        api, cli_bytes,
        "raw API/CLI bytes for {fixture_name}/{label}"
    );
    crate::golden::compare_ordered_bytes_generator_only(&native_bytes, &api).unwrap_or_else(
        |difference| panic!("strict Native/API output for {fixture_name}/{label}: {difference}"),
    );
    crate::golden::compare_ordered_bytes_generator_only(&native_bytes, &cli_bytes).unwrap_or_else(
        |difference| panic!("strict Native/CLI output for {fixture_name}/{label}: {difference}"),
    );
}
