//! Exact `Model::read_from_archive` observations are generated at runtime.
//! CLI mask29 is not a substitute for the library masks tested here.
#[path = "three_mf_import/cli.rs"]
mod cli;
#[path = "three_mf_import/current.rs"]
mod current;
#[path = "three_mf_import/snapshot.rs"]
mod snapshot;

use ares_core::{ConfigOverrides, LoadStrategy, ProfileSliceRequest};
use serde_json::{Value, json};
use std::path::Path;

fn native_model(native: &Value) -> Value {
    let mut model = json!({
        "object_count": native["object_count"], "volume_count": native["volume_count"],
        "instance_count": native["instance_count"], "objects": native["objects"]
    });
    for object in model["objects"].as_array_mut().unwrap() {
        for volume in object["volumes"].as_array_mut().unwrap() {
            let mut bytes = Vec::new();
            bytes.extend(
                volume["mesh_vertices_f32"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .flat_map(|vertex| vertex.as_array().unwrap().iter())
                    .flat_map(|coordinate| (coordinate.as_f64().unwrap() as f32).to_le_bytes()),
            );
            bytes.extend(
                volume["mesh_indices_u32"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .flat_map(|triangle| triangle.as_array().unwrap().iter())
                    .flat_map(|index| {
                        u32::try_from(index.as_u64().unwrap())
                            .unwrap()
                            .to_le_bytes()
                    }),
            );
            let volume = volume.as_object_mut().unwrap();
            volume.remove("mesh_vertices_f32");
            volume.remove("mesh_indices_u32");
            volume.remove("mesh_sha1_f32le_indices_u32le");
            volume.insert(
                "mesh_canonical_f32le_indices_u32le_hex".into(),
                bytes
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>()
                    .into(),
            );
        }
    }
    model
}

// Plater.cpp:9240–9395 policy, not an observed GUI notice.
fn policy_message(native: &Value, mask: u32) -> Option<&'static str> {
    if mask & 8 == 0 {
        return None;
    }
    match native["origin"].as_str().unwrap() {
        "From_Prusa" => Some("unsupported_geometry"),
        "From_Orca" if native["config_empty"] == true => Some("old_orca_geometry"),
        "From_BBS" if native["config_empty"] == true => {
            let version = native["file_version"]
                .as_str()
                .unwrap()
                .split('-')
                .next()
                .unwrap();
            let parts = version
                .split('.')
                .map(|part| part.parse::<u32>().unwrap())
                .collect::<Vec<_>>();
            Some(if parts.as_slice() <= [2, 3, 0, 2].as_slice() {
                "older_geometry"
            } else {
                "bambu_geometry"
            })
        }
        "From_Orca" | "From_BBS" | "From_Other" => None,
        origin => panic!("unknown upstream origin: {origin}"),
    }
}

async fn compare(runner: &crate::OrcaRunner, input: &Path, mask: u32) {
    let (native, artifact) = runner.three_mf_import_reference(input, mask).unwrap();
    assert_eq!(native["entry"], "Model::read_from_archive");
    assert_eq!(native["gui_policy_executed"], false);
    assert_eq!(native["strategy_mask"], mask);
    assert_eq!(
        native["source_pin"],
        "40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19"
    );
    let filename = input.file_name().unwrap().to_str().unwrap();
    let catalog = current::catalog();
    let overrides = ConfigOverrides::default();
    let result = ares_core::import_three_mf(
        std::fs::read(input).unwrap(),
        LoadStrategy::from_bits_retain(mask),
        ProfileSliceRequest {
            filename,
            catalog_json: &catalog,
            selection_json: current::SELECTION,
            plate: None,
            overrides: &overrides,
            placement: ares_core::Placement::None,
        },
    )
    .await;
    let imported = match result {
        Ok(imported) => imported,
        Err(error) => {
            std::fs::write(artifact.join("ares-error.txt"), error.to_string()).unwrap();
            assert_eq!(native["ok"], false, "{filename}/{mask}: {artifact:?}");
            assert_eq!(
                error.to_string(),
                native["exception"].as_str().unwrap(),
                "{filename}/{mask}: {artifact:?}"
            );
            return;
        }
    };
    let info = serde_json::to_value(imported.info).unwrap();
    let model = snapshot::model_snapshot(&imported.model);
    std::fs::write(
        artifact.join("ares.json"),
        serde_json::to_vec_pretty(&json!({"info": info, "model": model})).unwrap(),
    )
    .unwrap();
    assert_eq!(native["ok"], true, "{filename}/{mask}: {artifact:?}");
    assert_eq!(info["origin"], native["origin"], "{filename}/{mask}");
    assert_eq!(
        info["file_version"], native["file_version"],
        "{filename}/{mask}"
    );
    assert_eq!(
        info["config_loaded"], native["config_values"],
        "{filename}/{mask}"
    );
    assert_eq!(info["strategy_mask"], mask);
    assert_eq!(info["deferred_strategy_mask"], mask & !0x0f);
    assert_eq!(info["message"], json!(policy_message(&native, mask)));
    assert_eq!(
        model,
        native_model(&native),
        "{filename}/{mask}: {artifact:?}"
    );
    let geometry =
        mask & 8 == 0 || native["origin"] == "From_Prusa" || native["config_empty"] == true;
    assert_eq!(
        info["effective_strategy"],
        if geometry { "geometry" } else { "project" }
    );
    if geometry {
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
    }
}

fn fixtures(matrix: &str) -> Vec<std::path::PathBuf> {
    let root = crate::runner::repo_root().join("tests/parity/three-mf-geometry-import");
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(root.join("inputs.json")).unwrap()).unwrap();
    manifest[matrix]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| root.join(name.as_str().unwrap()))
        .collect()
}

#[tokio::test]
async fn project_strategy_matches_runtime_native_archive_import() {
    let Some(runner) = crate::OrcaRunner::from_env().unwrap() else {
        return;
    };
    for input in fixtures("project_geometry") {
        compare(&runner, &input, 30).await;
    }
}

#[tokio::test]
async fn geometry_strategy_matches_runtime_native_archive_import() {
    let Some(runner) = crate::OrcaRunner::from_env().unwrap() else {
        return;
    };
    for input in fixtures("project_geometry") {
        compare(&runner, &input, 4).await;
    }
}

#[tokio::test]
async fn raw_strategy_masks_match_runtime_native_archive_import() {
    let Some(runner) = crate::OrcaRunner::from_env().unwrap() else {
        return;
    };
    for input in fixtures("raw_masks") {
        for mask in [0, 1, 2, 4, 5, 8, 12, 15] {
            compare(&runner, &input, mask).await;
        }
    }
}
