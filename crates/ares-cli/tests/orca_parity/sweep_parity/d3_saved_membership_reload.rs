use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Value, json};

use super::temp_root;
use crate::{
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

fn swapped_fixture(input: &[u8]) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            config["timelapse_type"] = json!("1");
            config["enable_prime_tower"] = json!("1");
            config["prime_tower_brim_width"] = json!("-1");
            config["wipe_tower_y"] = json!(["250"]);
            config["bed_exclude_area"] = json!([]);
            bytes = serde_json::to_vec(&config).unwrap();
        } else if file.name() == "3D/3dmodel.model" {
            let mut model = String::from_utf8(bytes).unwrap();
            model = model
                .replace(
                    "objectid=\"2\" p:UUID=\"00000064-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"",
                    "objectid=\"2\" p:UUID=\"00000064-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 426 100 0\"",
                )
                .replace(
                    "objectid=\"4\" p:UUID=\"00000065-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 426 100 0\"",
                    "objectid=\"4\" p:UUID=\"00000065-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 40 40 0\"",
                );
            bytes = model.into_bytes();
        }
        output
            .start_file(
                file.name(),
                zip::write::SimpleFileOptions::DEFAULT.compression_method(file.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn saved_membership_follows_moved_build_items_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("saved-membership-reload-");
    let input = swapped_fixture(
        &fs::read(repo_root().join("tests/parity/saved-many-plates/overhang.3mf")).unwrap(),
    );
    let input_path = root.join("input.3mf");
    fs::write(&input_path, &input).unwrap();
    let argv: Vec<OsString> = [
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--outputdir"),
        OsString::from("out"),
        input_path.into_os_string(),
    ]
    .to_vec();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(native.status.code(), Some(0), "Native at {root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "Ares at {root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr at {root:?}");
    let native_out = root.join("native/cwd/out");
    let ares_out = root.join("ares/cwd/out");
    assert_eq!(
        inventory(&ares_out),
        inventory(&native_out),
        "inventory at {root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_out.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_out.join("result.json")).unwrap()),
        "result at {root:?}"
    );
    for entry in inventory(&native_out) {
        if entry.ends_with(".gcode") {
            assert_eq!(
                super::normal_gcode(&ares_out.join(&entry)),
                super::normal_gcode(&native_out.join(&entry)),
                "{entry} at {root:?}"
            );
        }
    }
}
