use std::io::{Cursor, Read, Write};

use super::plain_raw::compare_plain_raw;

const PLAIN: &[u8] = include_bytes!("../../../../../tests/parity/export-stl-plain-raw/plain.3mf");

// bbs_3mf.cpp:4464-4472 leaves the instance at identity for a build matrix
// whose linear part is singular or that holds a non-finite value.
#[test]
fn cli_top_level_export_stl_plain_singular_build_matrix_matches_native() {
    compare_plain_raw(
        "plain-singular-build",
        &[(
            "plain.3mf",
            with_build_transform("0 0 0 0 1 0 0 0 1 60 70 7"),
        )],
        false,
        &["obj_1_cube.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_nonfinite_build_matrix_matches_native() {
    compare_plain_raw(
        "plain-nonfinite-build",
        &[(
            "plain.3mf",
            with_build_transform("1e400 0 0 0 1 0 0 0 1 60 70 7"),
        )],
        false,
        &["obj_1_cube.stl"],
    );
}

fn with_build_transform(transform: &str) -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(PLAIN)).unwrap();
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut file = source.by_index(index).unwrap();
        let mut content = String::new();
        file.read_to_string(&mut content).unwrap();
        if file.name() == "3D/3dmodel.model" {
            let item = "<item objectid=\"1\"/>";
            assert_eq!(content.matches(item).count(), 1);
            content = content.replace(
                item,
                &format!("<item objectid=\"1\" transform=\"{transform}\"/>"),
            );
        }
        archive
            .start_file(file.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        archive.write_all(content.as_bytes()).unwrap();
    }
    archive.finish().unwrap().into_inner()
}
