//! Split to objects drops painted brim ears (`ModelObject::split` makes new
//! objects), compared with `tools/chain-probe/split.cpp`.

use std::io::{Cursor, Read, Write};
use std::process::Command;

use ares_core::{ConfigOverrides, PlaterSession};

use super::rewrite_archive;
use crate::runner::repo_root;

const MULTIVOLUME: &str = "tests/parity/planar-cut/clone-multivolume.3mf";
const BRIM_MEMBER: &str = "Metadata/brim_ear_points.txt";
const BRIM_TEXT: &str = "brim_points_format_version=0\nobject_id=1|1.000000 2.000000 0.010000 3.000000 4.000000 5.000000 0.000000 2.000000\n";

fn with_brim_points(input: &[u8]) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        output
            .start_file(file.name(), zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output
        .start_file(BRIM_MEMBER, zip::write::SimpleFileOptions::DEFAULT)
        .unwrap();
    output.write_all(BRIM_TEXT.as_bytes()).unwrap();
    output.finish().unwrap().into_inner()
}

fn copy_with_two_parts() -> Vec<u8> {
    let input = std::fs::read(repo_root().join(MULTIVOLUME)).unwrap();
    let input = rewrite_archive(&input, |name, text| {
        (name == "Metadata/model_settings.config")
            .then(|| text.replacen("subtype=\"negative_part\"", "subtype=\"normal_part\"", 1))
    });
    with_brim_points(&input)
}

fn has_brim_member(project: &[u8]) -> bool {
    let mut archive = zip::ZipArchive::new(Cursor::new(project)).unwrap();
    (0..archive.len()).any(|index| archive.by_index(index).unwrap().name() == BRIM_MEMBER)
}

#[test]
fn split_to_objects_drops_brim_points_like_original_split_probe() {
    let input = copy_with_two_parts();
    assert!(has_brim_member(&input), "fixture must carry painted ears");

    let mut session = PlaterSession::load(input.clone()).unwrap();
    session.split_to_objects(0, false).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert!(
        !has_brim_member(&saved),
        "split result retained source brim_ear_points.txt"
    );

    let Some(probe) = crate::native_environment::binary("ARES_ORCA_SPLIT_BIN") else {
        return;
    };
    let probe = probe.canonicalize().unwrap();
    let directory = tempfile::Builder::new()
        .prefix("brim-ears-split-")
        .tempdir()
        .unwrap();
    let fixture = directory.path().join("input.3mf");
    std::fs::write(&fixture, &input).unwrap();
    let project = directory.path().join("result.3mf");
    let gcode = directory.path().join("result.gcode");
    let manifest = directory.path().join("result.json");
    let data = directory.path().join("data");
    std::fs::create_dir(&data).unwrap();
    let resources = probe
        .ancestors()
        .nth(2)
        .unwrap()
        .join("share/split-actions/resources");
    let output = Command::new(&probe)
        .arg("objects")
        .arg(&fixture)
        .arg(&resources)
        .arg(&data)
        .arg(&project)
        .arg(&gcode)
        .arg(&manifest)
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .env("ORCA_REPLAY_SEED", "0")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "split probe failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let receipt: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&manifest).unwrap()).unwrap();
    assert_eq!(receipt["ok"], true);
    assert_eq!(receipt["after_split"]["object_count"], 2);
    let stored = std::fs::read(&project).unwrap();
    assert!(
        !has_brim_member(&stored),
        "original split kept source brim ears"
    );
}
