use std::{fmt::Write as _, path::Path};

use super::{ARCHIVE, compare_imported_cube, invoke_export, prepare_pair};

#[test]
fn exports_ascii_stl_with_annotated_facet_terminators() {
    let stl = ascii_cube()
        .replacen("    endloop\n", "    endloop facet boundary\n", 1)
        .replacen("  endfacet\n", "  endfacet\ttriangle record\n", 1);
    compare_imported_cube(stl.as_bytes());
}

#[test]
fn exports_ascii_stl_with_plain_facet_terminators() {
    compare_imported_cube(ascii_cube().as_bytes());
}

#[test]
fn rejects_ascii_stl_with_undelimited_facet_terminator() {
    let stl = ascii_cube().replacen("    endloop\n", "    endloopX\n", 1);
    let Some((runner, native, ares)) = prepare_pair(stl.as_bytes()) else {
        return;
    };
    let argv = ["--arrange", "0", "--export-3mf", ARCHIVE, "model.stl"];
    for (bin, dir) in [
        (runner.bin().as_path(), native),
        (Path::new(env!("CARGO_BIN_EXE_ares")), ares),
    ] {
        let output = invoke_export(bin, &dir, &argv);
        assert!(
            output.status.code().is_some_and(|code| code != 0),
            "{} {argv:?}: {}",
            dir.display(),
            output.status
        );
        assert!(!dir.join(ARCHIVE).exists());
    }
}

pub(super) fn ascii_cube() -> String {
    let vertices = [
        [0, 0, 0],
        [10, 0, 0],
        [10, 10, 0],
        [0, 10, 0],
        [0, 0, 10],
        [10, 0, 10],
        [10, 10, 10],
        [0, 10, 10],
    ];
    let faces = [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    let mut stl = String::from("solid cube\n");
    for face in faces {
        stl.push_str("  facet normal 0 0 0\n    outer loop\n");
        for i in face {
            let [x, y, z] = vertices[i];
            writeln!(stl, "      vertex {x} {y} {z}").unwrap();
        }
        stl.push_str("    endloop\n  endfacet\n");
    }
    stl.push_str("endsolid cube\n");
    stl
}
