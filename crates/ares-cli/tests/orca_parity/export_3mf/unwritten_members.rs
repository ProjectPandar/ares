use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

const BASE: &str = "tests/parity/brim-cross-entry/copy-far-wide.3mf";

#[test]
fn unsliced_export_drops_unknown_log_member() {
    assert_drops(
        "unknown-log",
        &[(
            "tests/parity/per-head-retraction-column/x2d_pla_auto_map_object_boundary.3mf",
            "00000.log",
        )],
    );
}

#[test]
fn unsliced_export_drops_model_settings_relationships() {
    assert_drops(
        "rels",
        &[(
            "tests/parity/planar-cut/center-offcenter.3mf",
            "Metadata/_rels/model_settings.config.rels",
        )],
    );
}

#[test]
fn unsliced_export_drops_stale_plate_gcode_members() {
    assert_drops(
        "stale-gcode",
        &[
            (
                "tests/parity/planar-cut/cut-dowel-cube.3mf",
                "Metadata/plate_1.gcode",
            ),
            (
                "tests/parity/planar-cut/cut-dowel-cube.3mf",
                "Metadata/plate_1.gcode.md5",
            ),
        ],
    );
}

/// The tracked single-nozzle base is re-exported once with live
/// Native (canonical settings, already byte-equal in both lanes),
/// then one targeted edit puts a single kind of non-re-emitted
/// member back, byte-copied from a census input of that kind. The
/// census inputs themselves are multi-nozzle, so they cannot witness
/// this route until the single-nozzle check is lifted.
fn assert_drops(label: &str, extras: &[(&str, &str)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join(label);
    let source = fs::read(repo_root().join(BASE)).unwrap();
    export(&root, "resave", runner.bin(), &source);
    let resaved = fs::read(root.join("resave/export.3mf")).unwrap();
    let input_bytes = with_members(&resaved, extras);
    let native = export(&root, "native", runner.bin(), &input_bytes);
    let ares = export(
        &root,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &input_bytes,
    );
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
    for members in [&native, &ares] {
        for (_, extra) in extras {
            assert!(
                members.iter().all(|(name, _)| name != extra),
                "{extra} must not be re-emitted in {label}"
            );
        }
    }
}

fn with_members(resaved: &[u8], extras: &[(&str, &str)]) -> Vec<u8> {
    let mut members = archive_members_of(resaved);
    for (source_rel, name) in extras {
        let source = fs::read(repo_root().join(source_rel)).unwrap();
        members.push(((*name).to_owned(), member_bytes(&source, name)));
    }
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in &members {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn export(root: &Path, label: &str, bin: &Path, input: &[u8]) -> Vec<(String, Vec<u8>)> {
    let cwd = root.join(label);
    fs::create_dir_all(&cwd).unwrap();
    fs::write(cwd.join("input.3mf"), input).unwrap();
    let result = crate::runner::native_command::output(
        std::process::Command::new(bin)
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--export-3mf", "export.3mf", "input.3mf"]),
    );
    assert!(
        result.status.success(),
        "{bin:?} failed in {cwd:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    archive_members(&cwd.join("export.3mf"))
}

fn archive_members_of(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|index| {
            let mut member = zip.by_index(index).unwrap();
            let mut data = Vec::new();
            member.read_to_end(&mut data).unwrap();
            (member.name().to_owned(), data)
        })
        .collect()
}

fn member_bytes(archive: &[u8], name: &str) -> Vec<u8> {
    let mut zip = ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut member = zip.by_name(name).unwrap();
    let mut bytes = Vec::new();
    member.read_to_end(&mut bytes).unwrap();
    bytes
}
