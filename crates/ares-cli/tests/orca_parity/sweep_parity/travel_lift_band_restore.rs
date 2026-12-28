//! GCodeWriter.cpp:936-978,1115-1139,1279-1293 and GCode.cpp:10886-10895:
//! travel Z restoration after a lift is suppressed, and eager-lift reset
//! outside the configured lift band.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn patch_lift_below(base: &[u8]) -> Vec<u8> {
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
                let count = cfg["retract_lift_below"].as_array().unwrap().len();
                cfg["retract_lift_below"] = serde_json::json!(vec!["2"; count]);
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

fn check_case(label: &str, fixture: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("travel-lift-band-{label}-"));
    let base = fs::read(repo_root().join(fixture)).unwrap();
    let input = root.join("input.3mf");
    fs::write(&input, patch_lift_below(&base)).unwrap();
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
fn h2c_tower_travel_restores_z_matches_native() {
    check_case(
        "h2c",
        "tests/parity/timelapse-object-exclusions/h2c-no-snapshot.3mf",
    );
}

#[test]
fn wrapping_retract_outside_lift_band_matches_native() {
    check_case(
        "wrapping",
        "tests/parity/role-wrapping-template-filament/wrap-indexed.3mf",
    );
}
