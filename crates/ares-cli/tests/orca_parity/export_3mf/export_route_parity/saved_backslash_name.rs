//! Parity coverage for backslash (`\`) in saved 3MF object names on unsliced
//! and sliced `--export-3mf` (`bbs_3mf.cpp:7359-7363`).
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{compare_3mf_export, run_side};
use crate::{
    case_support::export_3mf_sliced::compare_sliced_archives,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

fn saved_3mf_with_backslash_object_name() -> Vec<u8> {
    let source = repo_root().join("tests/parity/bbl-layer-object-labels/one-object.3mf");
    let bytes = fs::read(source).unwrap();
    let mut zin = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Cursor::new(Vec::new());
    let mut replaced = false;
    {
        let mut zout = ZipWriter::new(&mut out);
        for index in 0..zin.len() {
            let mut entry = zin.by_index(index).unwrap();
            let name = entry.name().to_owned();
            let mut data = Vec::new();
            entry.read_to_end(&mut data).unwrap();
            let updated = if name == "Metadata/model_settings.config" {
                let text = String::from_utf8(data).unwrap();
                let updated = text.replacen(
                    r#"<metadata key="name" value="cube0.stl"/>"#,
                    r#"<metadata key="name" value="foo\bar"/>"#,
                    1,
                );
                assert_ne!(updated, text, "expected object name entry");
                replaced = true;
                updated.into_bytes()
            } else {
                data
            };
            let options =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            zout.start_file(name, options).unwrap();
            zout.write_all(&updated).unwrap();
        }
        zout.finish().unwrap();
    }
    assert!(replaced);
    out.into_inner()
}

#[test]
fn saved_3mf_backslash_object_name_exports_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("saved-backslash-name");
    let archive = saved_3mf_with_backslash_object_name();
    let files: &[(&str, &[u8])] = &[("backslash.3mf", &archive)];

    compare_3mf_export(&root, &runner, "unsliced", &[], files);

    let argv: Vec<String> = ["--slice", "0", "--export-3mf", "out.3mf", "backslash.3mf"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let base = root.join("sliced");
    let (native, native_dir) = run_side(&base, "native", runner.bin(), &argv, files);
    assert!(
        native.status.success(),
        "Native sliced: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = run_side(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert!(
        ares.status.success(),
        "Ares sliced: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_sliced_archives(&native_dir.join("out.3mf"), &ares_dir.join("out.3mf"));
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "sliced result.json differs"
    );
}
