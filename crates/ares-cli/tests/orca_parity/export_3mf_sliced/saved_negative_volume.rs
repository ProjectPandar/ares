use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use regex::Regex;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::super::export_3mf_sliced::{comparator, invoke};
use crate::OrcaRunner;

const SLICED_ARGV: [&str; 7] = [
    "--slice",
    "1",
    "--arrange",
    "0",
    "--export-3mf",
    "export.3mf",
    "input.3mf",
];

// Canonicalize a tracked GUI-saved fixture through an unsliced Native
// re-export so the measured input is Native-written, exactly like the
// saved-project match tests. Returns the seed bytes.
fn write_resaved_input(runner: &OrcaRunner, root: &Path, label: &str, fixture: &[u8]) -> Vec<u8> {
    let resave = root.join(format!("{label}-resave/cwd"));
    fs::create_dir_all(resave.join("out")).unwrap();
    fs::write(resave.join("fixture.3mf"), fixture).unwrap();
    assert_eq!(
        invoke(
            runner.bin(),
            &resave,
            &["--export-3mf", "saved.3mf", "fixture.3mf"],
        ),
        Some(0),
        "{label} resave failed"
    );
    let input = fs::read(resave.join("saved.3mf")).unwrap();
    let _project = ares_core::load_project(&input).unwrap();
    input
}

// Delete the one negative volume (part record, object element, component
// reference) — the archive-level image of deleting the part in the GUI.
// The result is re-saved through Native before it is measured.
fn remove_negative_volume(fixture: &[u8]) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(fixture)).unwrap();
    let mut members = Vec::new();
    for index in 0..reader.len() {
        let mut member = reader.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        members.push((name, bytes));
    }
    let settings = members
        .iter()
        .find(|(name, _)| name == "Metadata/model_settings.config")
        .map(|(_, bytes)| String::from_utf8(bytes.clone()).unwrap())
        .unwrap();
    let part_ids = Regex::new(r#"<part id="(\d+)" subtype="negative_part">"#)
        .unwrap()
        .captures_iter(&settings)
        .map(|captures| captures[1].to_owned())
        .collect::<Vec<_>>();
    assert_eq!(part_ids.len(), 1, "exactly one negative volume expected");

    let mut edited = Vec::new();
    let mut dropped = Vec::new();
    for (name, bytes) in &members {
        let mut bytes = bytes.clone();
        if name == "Metadata/model_settings.config" {
            let mut text = String::from_utf8(bytes).unwrap();
            for id in &part_ids {
                text = Regex::new(&format!(
                    r#"<part id="{id}" subtype="negative_part">.*?</part>"#
                ))
                .unwrap()
                .replace(&text, "")
                .into_owned();
            }
            bytes = text.into_bytes();
        } else if name.ends_with(".model") {
            let mut text = String::from_utf8(bytes.clone()).unwrap();
            for id in &part_ids {
                text = Regex::new(&format!(r#"<component objectid="{id}"[^>]*/>"#))
                    .unwrap()
                    .replace_all(&text, "")
                    .into_owned();
                text = Regex::new(&format!(r#"(?s)<object id="{id}"[^>]*>.*?</object>"#))
                    .unwrap()
                    .replace_all(&text, "")
                    .into_owned();
            }
            if !text.contains("<object ") {
                dropped.push(name.clone());
                continue;
            }
            bytes = text.into_bytes();
        }
        edited.push((name.clone(), bytes));
    }
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in edited {
        let mut bytes = bytes;
        if name.ends_with(".rels") && !dropped.is_empty() {
            let mut text = String::from_utf8(bytes).unwrap();
            for member in &dropped {
                let base = member.rsplit('/').next().unwrap();
                text = Regex::new(&format!(r#"<Relationship[^>]*Target="[^"]*{base}"[^>]*/>"#))
                    .unwrap()
                    .replace_all(&text, "")
                    .into_owned();
            }
            bytes = text.into_bytes();
        }
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn assert_sliced_match(runner: &OrcaRunner, root: &Path, label: &str, input: &[u8]) {
    let native_cwd = root.join(format!("{label}-native/cwd"));
    let ares_cwd = root.join(format!("{label}-ares/cwd"));
    for dir in [&native_cwd, &ares_cwd] {
        fs::create_dir_all(dir.join("out")).unwrap();
        fs::write(dir.join("input.3mf"), input).unwrap();
    }
    assert_eq!(invoke(runner.bin(), &native_cwd, &SLICED_ARGV), Some(0));
    let native = comparator::read_members(&native_cwd.join("export.3mf"));
    assert_eq!(native.len(), 13);
    assert_eq!(
        invoke(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &ares_cwd,
            &SLICED_ARGV
        ),
        Some(0),
        "sliced export failed"
    );
    let actual = comparator::read_members(&ares_cwd.join("export.3mf"));
    let gcode = &actual
        .iter()
        .find(|entry| entry.name == "Metadata/plate_1.gcode")
        .unwrap()
        .bytes;
    assert_eq!(
        std::str::from_utf8(gcode)
            .unwrap()
            .split('\n')
            .filter(|line| line.starts_with("; generated by "))
            .collect::<Vec<_>>(),
        [concat!(
            "; generated by OrcaSlicer Ares-",
            env!("CARGO_PKG_VERSION"),
            " on 1980-01-01 at 00:00:00"
        )]
    );
    let plate_json = |members: &[comparator::Member]| {
        members
            .iter()
            .position(|entry| entry.name == "Metadata/plate_1.json")
            .unwrap()
    };
    assert_eq!(
        native[plate_json(&native)].bytes,
        actual[plate_json(&actual)].bytes,
        "plate JSON bytes differ"
    );
    comparator::compare_members(native, actual);
    for cwd in [&native_cwd, &ares_cwd] {
        assert!(!cwd.join("plate_1.gcode").exists());
        assert_eq!(fs::read_dir(cwd.join("out")).unwrap().count(), 0);
    }
}

#[test]
fn cli_saved_sliced_3mf_with_one_negative_volume_matches_native_archive() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let fixture =
        include_bytes!("../../../../../tests/parity/seam-paint-volumes/x1c-hole-plain.3mf");
    let input = write_resaved_input(&runner, root, "negative", fixture);
    let project = ares_core::load_project(&input).unwrap();
    let [object] = project.objects() else {
        panic!("one object expected")
    };
    assert_eq!(
        object
            .volumes()
            .iter()
            .filter(|volume| volume.volume_type() == ares_core::ProjectVolumeType::NegativeVolume)
            .count(),
        1
    );
    assert_eq!(object.instances().len(), 1);
    assert_eq!(project.plates().len(), 1);
    assert_sliced_match(&runner, root, "negative", &input);
}

#[test]
fn cli_saved_sliced_3mf_with_belt_negative_volume_refuses() {
    // Deferred: the belt control (no volume) refuses on this route too, so
    // the belt shape does not isolate the volume-type gate.
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let fixture =
        include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-negative-volume.3mf");
    let input = write_resaved_input(&runner, root, "belt-negative", fixture);
    let native_cwd = root.join("belt-negative-native/cwd");
    let ares_cwd = root.join("belt-negative-ares/cwd");
    for dir in [&native_cwd, &ares_cwd] {
        fs::create_dir_all(dir.join("out")).unwrap();
        fs::write(dir.join("input.3mf"), &input).unwrap();
    }
    assert_eq!(invoke(runner.bin(), &native_cwd, &SLICED_ARGV), Some(0));
    assert_eq!(
        invoke(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &ares_cwd,
            &SLICED_ARGV
        ),
        Some(243),
        "belt negative sliced export must keep refusing"
    );
    assert!(!ares_cwd.join("export.3mf").exists());
}

#[test]
fn cli_saved_sliced_3mf_without_negative_volume_matches_native_archive() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let fixture =
        include_bytes!("../../../../../tests/parity/seam-paint-volumes/x1c-hole-plain.3mf");
    let removed = remove_negative_volume(fixture);
    let input = write_resaved_input(&runner, root, "negative-removed", &removed);
    let project = ares_core::load_project(&input).unwrap();
    let [object] = project.objects() else {
        panic!("one object expected")
    };
    assert!(
        !object
            .volumes()
            .iter()
            .any(|volume| volume.volume_type() == ares_core::ProjectVolumeType::NegativeVolume)
    );
    assert_eq!(object.instances().len(), 1);
    assert_eq!(project.plates().len(), 1);
    assert_sliced_match(&runner, root, "negative-removed", &input);
}
