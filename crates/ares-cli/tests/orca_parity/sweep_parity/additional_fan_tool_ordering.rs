//! `ToolOrdering.cpp:1314-1333`, `GCode.cpp:3630,3656,3790,3833-3881`: the
//! additional-fan placeholder follows the export tool ordering, not the
//! configured object extruder list, and includes height-range selection only
//! through emitted tools.

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, native_stream_case, repo_root};

const UPSTREAM: &[&str] = &[
    "GCode/ToolOrdering.cpp:1314-1333",
    "GCode.cpp:3630,3656,3790,3833-3881",
];

const CASES: [(&str, &str, &[u8]); 3] = [
    (
        "above",
        "e7b813e81b6cb5db90d8a6615a79ad6cc174aff3963e118605c849d5e49f9c61",
        include_bytes!("../../../../../tests/parity/additional-fan-height-ranges/above.3mf"),
    ),
    (
        "inside",
        "a1b0eb003a5833b41c977b522f93ec9db23d334344e4e907e315a9c0e1c31fe1",
        include_bytes!("../../../../../tests/parity/additional-fan-height-ranges/inside.3mf"),
    ),
    (
        "byobj",
        "7c18c899dac613957f1c02d3e1c76ca3443f7869702797d4a2c8c26dc003dea0",
        include_bytes!("../../../../../tests/parity/additional-fan-height-ranges/byobj.3mf"),
    ),
];

#[test]
fn height_range_above_object_keeps_tool_ordering_additional_fan() {
    check(CASES[0]);
}

#[test]
fn height_range_inside_object_keeps_tool_ordering_additional_fan() {
    check(CASES[1]);
}

#[test]
fn by_object_height_range_keeps_tool_ordering_additional_fan() {
    check(CASES[2]);
}

fn check((label, sha, project): (&str, &str, &[u8])) {
    native_stream_case::check(
        ("additional-fan-height-ranges", UPSTREAM),
        label,
        project,
        sha,
        (false, |reference, replay| {
            for native in [reference, replay] {
                let lines: Vec<&str> = native.native.lines().collect();
                assert!(lines.contains(&";A 10 true false 0 0"), "{:?}", native.root);
                assert!(lines.contains(&";B 0 10 false"), "{:?}", native.root);
                assert!(lines.contains(&";C 10"), "{:?}", native.root);
                assert!(lines.contains(&";D 10 false"), "{:?}", native.root);
                assert!(!lines.iter().any(|line| line.starts_with(";A 80")));
            }
        }),
    );
}

#[test]
fn by_object_tower_uses_ordering_usage_mask() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let source =
        fs::read(repo_root().join("tests/parity/type2-tower-entry-z/mytoolchanger-two-tools.3mf"))
            .unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut output);
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            let name = entry.name().to_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            if name == "Metadata/project_settings.config" {
                let mut config: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                config["print_sequence"] = serde_json::json!("by object");
                bytes = serde_json::to_vec(&config).unwrap();
            }
            writer
                .start_file(
                    name,
                    zip::write::SimpleFileOptions::default()
                        .compression_method(entry.compression()),
                )
                .unwrap();
            writer.write_all(&bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    let root = temp_root("additional-fan-byobj-tower-");
    let input = root.join("input.3mf");
    fs::write(&input, output.into_inner()).unwrap();
    let argv: Vec<OsString> = ["--slice", "0", "--outputdir", "out"]
        .into_iter()
        .map(OsString::from)
        .chain(std::iter::once(input.into_os_string()))
        .collect();
    compare_slice(&runner, &root, &argv);
}
