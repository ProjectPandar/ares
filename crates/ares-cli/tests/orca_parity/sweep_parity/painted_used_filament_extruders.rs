//! Model.cpp:2682-2743, Print.cpp:689-805: painted facet states, volume base
//! extruders, and height-range extruders feed the used-filament set.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn patch_project_settings(base: &[u8], pairs: &[(&str, serde_json::Value)]) -> Vec<u8> {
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
                for (key, value) in pairs {
                    obj.insert((*key).to_owned(), value.clone());
                }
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

fn check_case(label: &str, fixture: &str, pairs: &[(&str, serde_json::Value)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("painted-used-filament-{label}-"));
    let base = fs::read(repo_root().join(fixture)).unwrap();
    let input = root.join("input.3mf");
    fs::write(&input, patch_project_settings(&base, pairs)).unwrap();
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
fn pshared_painted_prime_tower_matches_native() {
    check_case(
        "pshared-tower",
        "tests/parity/saved-painted/pshared.3mf",
        &[("enable_prime_tower", serde_json::json!("1"))],
    );
}

#[test]
fn pshared_painted_by_object_matches_native() {
    check_case(
        "pshared-by-object",
        "tests/parity/saved-painted/pshared.3mf",
        &[("print_sequence", serde_json::json!("by object"))],
    );
}

#[test]
fn clone_painted_prime_tower_matches_native() {
    check_case(
        "clone-tower",
        "tests/parity/planar-cut/clone-painted.3mf",
        &[("enable_prime_tower", serde_json::json!("1"))],
    );
}

#[test]
fn clone_painted_by_object_matches_native() {
    check_case(
        "clone-by-object",
        "tests/parity/planar-cut/clone-painted.3mf",
        &[("print_sequence", serde_json::json!("by object"))],
    );
}

#[test]
fn painted_gradient_by_object_matches_native() {
    check_case(
        "gradient-by-object",
        "tests/parity/mixed-filament-runtime/painted-gradient.3mf",
        &[("print_sequence", serde_json::json!("by object"))],
    );
}
