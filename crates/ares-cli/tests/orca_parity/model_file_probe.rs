//! Runtime parity against the original `Model` functions in Plater order
//! (`tools/chain-probe/model-file.cpp`): generated STL/OLTP/OBJ/AMF/DRC files
//! with scripted answers, comparing typed info, errors and the written 3MF.

use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read},
    path::Path,
    process::Command,
};

use ares_core::{
    ModelFileDecisions, ModelFileInfo, ModelUnitScale, export_project_3mf, finish_model_file,
    read_model_file,
};
use zip::ZipArchive;

use crate::native_environment;

#[path = "model_file_probe/generator.rs"]
mod generator;

fn model_members(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = BTreeMap::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let name = file.name().to_owned();
        if !name.starts_with("3D/") || name.contains("_rels") {
            continue;
        }
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        let text = String::from_utf8_lossy(&data);
        let mut cleaned = String::new();
        for line in text.lines() {
            if line.contains("CreationDate") || line.contains("ModificationDate") {
                continue;
            }
            cleaned.push_str(&strip_uuids(line.to_owned()));
            cleaned.push('\n');
        }
        out.insert(name, cleaned.into_bytes());
    }
    out
}

fn strip_uuids(mut line: String) -> String {
    while let Some(start) = line.find("UUID=\"") {
        let Some(end) = line[start + 6..].find('"') else {
            break;
        };
        line.replace_range(start..start + 6 + end + 1, "");
    }
    line
}

fn info_json(info: &ModelFileInfo) -> serde_json::Value {
    serde_json::json!({
        "error": serde_json::Value::Null,
        "format": info.format,
        "objectNames": info.object_names,
        "useInches": info.use_inches,
        "zeroVolumeRemoved": info.zero_volume_removed,
        "unitHint": info.unit_hint,
        "multipart": info.multipart,
        "colorsDropped": info.colors_dropped,
        "mustNotCenter": info.must_not_center,
    })
}

fn artifact_root() -> tempfile::TempDir {
    match native_environment::value("ARES_PARITY_ARTIFACT_ROOT") {
        Some(root) => {
            let root = Path::new(&root);
            fs::create_dir_all(root).unwrap();
            tempfile::Builder::new()
                .prefix("model-file-probe-")
                .tempdir_in(root)
                .unwrap()
        }
        None => tempfile::tempdir().unwrap(),
    }
}

#[test]
fn model_file_probe_random_matrix_matches_original() {
    let Some(probe) = native_environment::binary("ARES_ORCA_MODEL_FILE_BIN") else {
        return;
    };
    let root = artifact_root();
    let cases = generator::cases();
    assert!(cases.len() >= 300);
    let mut rng = generator::probe_rng();
    for (index, case) in cases.iter().enumerate() {
        let name = &case.name;
        let bytes = &case.bytes;
        let input = root.path().join(name);
        fs::write(&input, bytes).unwrap();
        let preferred = [0.0, 45.0, 90.0][rng.range(3) as usize];
        let bed_x = rng.f32(0., 200.).to_string();
        let bed_y = rng.f32(0., 200.).to_string();
        let answer = ["none", "meters", "inches"][rng.range(3) as usize];
        let merge = rng.range(2) == 1;
        let probe_3mf = root.path().join(format!("probe{index}.3mf"));
        let probe_json = root.path().join(format!("probe{index}.json"));
        let status = Command::new(&probe)
            .args([
                input.to_str().unwrap(),
                &preferred.to_string(),
                &bed_x,
                &bed_y,
                answer,
                if merge { "1" } else { "0" },
                probe_3mf.to_str().unwrap(),
                probe_json.to_str().unwrap(),
            ])
            .status()
            .unwrap();
        assert!(status.success(), "probe failed for {name}");
        let reference: serde_json::Value =
            serde_json::from_slice(&fs::read(&probe_json).unwrap()).unwrap();
        let loaded = match read_model_file(name, bytes) {
            Ok(loaded) => loaded,
            Err(error) => {
                assert_eq!(reference["error"], error.to_string(), "{name}");
                continue;
            }
        };
        assert!(
            reference["error"].is_null(),
            "{name}: probe error {}",
            reference["error"]
        );
        assert_eq!(info_json(loaded.info()), reference, "{name} info");
        let decisions = ModelFileDecisions {
            unit_scale: match answer {
                "meters" => Some(ModelUnitScale::Meters),
                "inches" => Some(ModelUnitScale::Inches),
                _ => None,
            },
            merge_multipart: merge,
        };
        let project = finish_model_file(
            loaded,
            decisions,
            preferred,
            [bed_x.parse().unwrap(), bed_y.parse().unwrap()],
        )
        .unwrap();
        let ours = export_project_3mf(&project).unwrap();
        let expected = fs::read(&probe_3mf).unwrap();
        assert_eq!(model_members(&ours), model_members(&expected), "{name} 3mf");
    }
}
