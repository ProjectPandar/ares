use std::{
    fs,
    io::{Cursor, Read, Write},
    process::Command,
};

const IDEX_COPY: &[u8] =
    include_bytes!("../../../tests/parity/imex-plate-routing/whole-file/idex-copy-standard.3mf");

fn moved_into_reserved_zone() -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(IDEX_COPY)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "3D/3dmodel.model" {
            let text = String::from_utf8(bytes).unwrap();
            bytes = text
                .replace(
                    "transform=\"1 0 0 0 1 0 0 0 1 150 280 0\"",
                    "transform=\"1 0 0 0 1 0 0 0 1 300 280 0\"",
                )
                .into_bytes();
        }
        output
            .start_file(
                entry.name(),
                zip::write::SimpleFileOptions::default().compression_method(entry.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn slice(input: &std::path::Path, output_dir: &str) -> (std::process::Output, String) {
    let root = input.parent().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(root)
        .args(["--slice", "0", "--outputdir", output_dir])
        .arg(input)
        .output()
        .unwrap();
    let gcode = fs::read(root.join(output_dir).join("plate_1.gcode"))
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    (output, gcode)
}

#[test]
fn cli_slices_idex_object_in_a_reserved_zone_like_the_original() {
    let temp = tempfile::tempdir().unwrap();
    let original = temp.path().join("original.3mf");
    let moved = temp.path().join("moved.3mf");
    fs::write(&original, IDEX_COPY).unwrap();
    fs::write(&moved, moved_into_reserved_zone()).unwrap();

    let (status, baseline) = slice(&original, "out-original");
    assert!(
        status.status.success(),
        "original: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    let (status, sliced) = slice(&moved, "out-moved");
    assert!(
        status.status.success(),
        "moved: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    for gcode in [&baseline, &sliced] {
        assert!(gcode.lines().any(|line| line.contains(" T0")));
        assert!(gcode.lines().any(|line| line.contains(" T1")));
    }
    assert!(
        !sliced.contains("Cannot slice: an object overlaps"),
        "CLI must not reject the IMEX placement"
    );
}
