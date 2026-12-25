//! ToolOrdering.cpp:2324-2342,2705-2726: whole-layer mixed-filament resolution
//! uses gradient `start` on layer 0 only, then reverts to snapped ratios.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn patch_gradient(base: &[u8], range: &str) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if name == "Metadata/project_settings.config" {
                let mut cfg: serde_json::Value = serde_json::from_slice(&data).unwrap();
                let obj = cfg.as_object_mut().unwrap();
                obj.insert(
                    "filament_mixed_gradient".to_owned(),
                    serde_json::json!(["0", "0", "1"]),
                );
                obj.insert(
                    "filament_mixed_gradient_range".to_owned(),
                    serde_json::json!(["", "", range]),
                );
                data = serde_json::to_vec_pretty(&cfg).unwrap();
            }
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn check_case(label: &str, fixture: &str, range: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("mixed-gradient-whole-{label}-"));
    let base = fs::read(repo_root().join(fixture)).unwrap();
    let project = patch_gradient(&base, range);
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}

#[test]
fn mixed_gradient_whole_layer_custom_range_matches_native() {
    check_case(
        "custom-range",
        "tests/parity/mixed-filament-runtime/alternating.3mf",
        "0.1,0.9",
    );
}

#[test]
fn mixed_gradient_whole_layer_default_range_matches_native() {
    check_case(
        "default-range",
        "tests/parity/mixed-filament-runtime/alternating.3mf",
        "",
    );
}

#[test]
fn mixed_gradient_sublayer_control_matches_native() {
    check_case(
        "sublayer-control",
        "tests/parity/mixed-filament-runtime/fixed-split.3mf",
        "0.1,0.9",
    );
}
