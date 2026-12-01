//! Supported CLI export/slice control: first-file mask29 and arrange1,
//! not an exact-mask4 or whole-output byte-equivalence assertion.
use ares_core::{ConfigOverrides, LoadStrategy, ProfileSliceRequest};
use serde_json::{Value, json};
use std::{fs, path::Path};

fn stage_current(data: &Path, catalog: &Value) {
    let system = data.join("system");
    let vendor = &catalog["vendors"][0];
    let directory = system.join("SyntheticCurrent");
    fs::create_dir_all(&directory).unwrap();
    let mut index = vendor["index"].clone();
    index["version"] = json!("2.5.0.0");
    index["machine_model_list"] = json!([{"name":"SyntheticCube", "sub_path":"model.json"}]);
    for (list, file) in [
        ("machine_list", "machine.json"),
        ("process_list", "process.json"),
        ("filament_list", "filament.json"),
    ] {
        index[list][0]["name"] = vendor["files"][file]["name"].clone();
    }
    fs::write(
        system.join("SyntheticCurrent.json"),
        serde_json::to_vec_pretty(&index).unwrap(),
    )
    .unwrap();
    fs::write(directory.join("model.json"), serde_json::to_vec_pretty(&json!({
        "type":"machine_model", "name":"SyntheticCube", "nozzle_diameter":"0.4", "printer_technology":"FFF"
    })).unwrap()).unwrap();
    for (name, document) in vendor["files"].as_object().unwrap() {
        let mut document = document.clone();
        document["version"] = json!("2.5.0.0");
        // Config::load_from_json requires string elements in numeric vectors.
        for value in document
            .as_object_mut()
            .unwrap()
            .values_mut()
            .filter_map(Value::as_array_mut)
            .flatten()
            .filter(|value| value.is_number())
        {
            *value = Value::String(value.to_string());
        }
        if name == "process.json" {
            document["compatible_printers"] = json!(["current-machine"]);
        }
        fs::write(
            directory.join(name),
            serde_json::to_vec_pretty(&document).unwrap(),
        )
        .unwrap();
    }
}

#[tokio::test]
async fn current_geometry_uses_runtime_cli_export_and_slice_cache() {
    let Some(runner) = crate::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let work = tempfile::Builder::new()
        .prefix("three-mf-cli-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let catalog = super::current::catalog();
    let catalog_value: Value = serde_json::from_str(&catalog).unwrap();
    let data = work.join("export-data");
    let slice_data = work.join("slice-data");
    // Each command starts with the same input-only vendor tree. Native's cache
    // writes from export must not become implicit inputs to the slice control.
    stage_current(&data, &catalog_value);
    stage_current(&slice_data, &catalog_value);
    let profiles = data.join("system/SyntheticCurrent");
    let input =
        crate::runner::repo_root().join("tests/parity/three-mf-geometry-import/other-absent.3mf");
    let output = work.join("native-project.3mf");
    crate::runner::stages::run(
        runner.bin(),
        [
            "--datadir".into(),
            data.to_string_lossy().into_owned(),
            "--load-settings".into(),
            format!(
                "{};{}",
                profiles.join("machine.json").display(),
                profiles.join("process.json").display()
            ),
            "--load-filaments".into(),
            profiles
                .join("filament.json")
                .to_string_lossy()
                .into_owned(),
            "--arrange".into(),
            "1".into(),
            "--export-3mf".into(),
            output.to_string_lossy().into_owned(),
            input.to_string_lossy().into_owned(),
        ],
        crate::runner::stages::Stage::Export,
        &work,
    )
    .unwrap();
    let native = work.join("native");
    fs::create_dir(&native).unwrap();
    // Export diagnostics must not become implicit inputs to the slice command.
    let slice_work = work.join("slice-command");
    fs::create_dir(&slice_work).unwrap();
    crate::runner::stages::run(
        runner.bin(),
        [
            "--datadir".into(),
            slice_data.to_string_lossy().into_owned(),
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            native.to_string_lossy().into_owned(),
            output.to_string_lossy().into_owned(),
        ],
        crate::runner::stages::Stage::Slice,
        &slice_work,
    )
    .unwrap();
    assert!(!fs::read(native.join("plate_1.gcode")).unwrap().is_empty());
    let overrides = ConfigOverrides::default();
    let imported = ares_core::import_three_mf(
        fs::read(output).unwrap(),
        LoadStrategy::from_bits_retain(30),
        ProfileSliceRequest {
            filename: "native-export.3mf",
            catalog_json: &catalog,
            selection_json: super::current::SELECTION,
            plate: None,
            overrides: &overrides,
            placement: ares_core::Placement::None,
        },
    )
    .await
    .unwrap();
    assert_eq!(
        imported.info.effective_strategy,
        ares_core::ThreeMfImportDecision::Project
    );
    assert!(!imported.model.objects().is_empty());
    assert_eq!(
        imported.model.settings().process.object.layer_height.0,
        0.27
    );
    assert_eq!(
        imported
            .model
            .settings()
            .project
            .preset
            .printer_settings_id
            .0,
        "current-machine"
    );
    let geometry = ares_core::import_three_mf(
        fs::read(input).unwrap(),
        LoadStrategy::LOAD_MODEL,
        ProfileSliceRequest {
            filename: "other-absent.3mf",
            catalog_json: &catalog,
            selection_json: super::current::SELECTION,
            plate: None,
            overrides: &overrides,
            placement: ares_core::Placement::None,
        },
    )
    .await
    .unwrap();
    assert_eq!(
        geometry.model.objects().len(),
        imported.model.objects().len()
    );
}
