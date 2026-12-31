use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::saved_multi_object::check;
use super::{archive_members, compare_archive_members};
use crate::OrcaRunner;
use crate::runner::native_command::Command;

const SEED: &[u8] =
    include_bytes!("../../../../../tests/parity/saved-texture-displacement/tex-ref.3mf");
const JSON: &str = "Metadata/texture_displacement/104.json";
const PNG: &str = "Metadata/texture_displacement/104_0.png";

fn rewrite(seed: &[u8], edit: impl FnOnce(&mut Vec<(String, Vec<u8>)>)) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(seed)).unwrap();
    let mut entries = Vec::new();
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        entries.push((name, bytes));
    }
    edit(&mut entries);
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(&bytes).unwrap();
    }
    archive.finish().unwrap().into_inner()
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn write_stored_zip(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, bytes) in entries {
        let name = name.as_bytes();
        let crc = crc32(bytes);
        let offset = out.len() as u32;
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(bytes);
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        central.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name);
    }
    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn corrupt_crc(archive: Vec<u8>, target: &str) -> Vec<u8> {
    let mut data = archive;
    for (signature, name_offset, crc_offset) in [
        (&b"PK\x03\x04"[..], 30usize, 14usize),
        (&b"PK\x01\x02"[..], 46usize, 16usize),
    ] {
        let mut at = 0;
        while let Some(found) = data[at..].windows(4).position(|window| window == signature) {
            let start = at + found;
            let name_start = start + name_offset;
            if data[name_start..].starts_with(target.as_bytes()) {
                data[start + crc_offset..start + crc_offset + 4]
                    .copy_from_slice(&0xDEAD_BEEFu32.to_le_bytes());
            }
            at = start + 4;
        }
    }
    data
}

fn broken_cases() -> Vec<(&'static str, Vec<u8>, &'static str)> {
    let original_json: serde_json::Value = {
        let mut source = ZipArchive::new(Cursor::new(SEED)).unwrap();
        let mut text = String::new();
        source
            .by_name(JSON)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        serde_json::from_str(&text).unwrap()
    };
    let edit_json = |change: &dyn Fn(&mut serde_json::Value)| {
        rewrite(SEED, |entries| {
            let mut json = original_json.clone();
            change(&mut json);
            let index = entries.iter().position(|(name, _)| name == JSON).unwrap();
            entries[index].1 = serde_json::to_vec(&json).unwrap();
        })
    };
    let mut cases: Vec<(&'static str, Vec<u8>, &'static str)> = vec![
        (
            "missing-json",
            rewrite(SEED, |entries| entries.retain(|(name, _)| name != JSON)),
            "Missing texture displacement data: Metadata/texture_displacement/104.json\n",
        ),
        (
            "malformed-json",
            rewrite(SEED, |entries| {
                entries.iter_mut().find(|(name, _)| name == JSON).unwrap().1 =
                    b"{not json".to_vec();
            }),
            "Malformed texture displacement data: Metadata/texture_displacement/104.json\n",
        ),
        (
            "json-no-object",
            rewrite(SEED, |entries| {
                entries.iter_mut().find(|(name, _)| name == JSON).unwrap().1 = b"[]".to_vec();
            }),
            "Malformed texture displacement data: Metadata/texture_displacement/104.json\n",
        ),
        (
            "slot-outside",
            edit_json(&|json| json["layers"][0]["slot"] = serde_json::json!(8)),
            "Malformed texture displacement data: Metadata/texture_displacement/104.json\n",
        ),
        (
            "wrong-typed-array",
            edit_json(&|json| json["layers"][0]["offset"] = serde_json::json!([0, "x"])),
            "Malformed texture displacement data: Metadata/texture_displacement/104.json\n",
        ),
        (
            "wrong-typed-scalar",
            edit_json(&|json| {
                json["layers"][0]["depth_mm"] = serde_json::json!("deep");
                json["layers"][0]["midlevel"] = serde_json::json!([]);
            }),
            "",
        ),
        (
            "layer-not-object",
            edit_json(&|json| {
                json["layers"]
                    .as_array_mut()
                    .unwrap()
                    .push(serde_json::json!("junk"));
                json["layers"]
                    .as_array_mut()
                    .unwrap()
                    .push(serde_json::json!(3));
            }),
            "",
        ),
        (
            "missing-layers",
            edit_json(&|json| {
                json.as_object_mut().unwrap().remove("layers");
            }),
            "",
        ),
        (
            "missing-image",
            rewrite(SEED, |entries| entries.retain(|(name, _)| name != PNG)),
            "Missing texture displacement image: Metadata/texture_displacement/104_0.png\n",
        ),
        (
            "corrupt-member",
            corrupt_crc(
                rewrite(SEED, |entries| {
                    for (name, bytes) in entries.iter_mut() {
                        if name == PNG {
                            *bytes = bytes.clone();
                        }
                    }
                }),
                PNG,
            ),
            "Error while reading texture displacement data\nMissing texture displacement image: Metadata/texture_displacement/104_0.png\n",
        ),
        ("duplicate-member", Vec::new(), ""),
    ];
    let mut stored_entries = {
        let mut source = ZipArchive::new(Cursor::new(SEED)).unwrap();
        let mut entries = Vec::new();
        for index in 0..source.len() {
            let mut member = source.by_index(index).unwrap();
            let name = member.name().to_owned();
            let mut bytes = Vec::new();
            member.read_to_end(&mut bytes).unwrap();
            entries.push((name, bytes));
        }
        entries
    };
    let stored = write_stored_zip(&stored_entries);
    let corrupt = cases
        .iter_mut()
        .find(|(name, _, _)| *name == "corrupt-member")
        .unwrap();
    corrupt.1 = corrupt_crc(stored, PNG);
    stored_entries.push((JSON.to_owned(), b"{bad".to_vec()));
    let duplicate = cases
        .iter_mut()
        .find(|(name, _, _)| *name == "duplicate-member")
        .unwrap();
    duplicate.1 = write_stored_zip(&stored_entries);
    cases
}

#[test]
fn broken_texture_displacement_is_recoverable_and_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (name, input, expected_log) in broken_cases() {
        let root = runner
            .work_dir()
            .join(format!("texture-displacement-{name}"));
        check(&runner, &root, &input);
        let native_log = fs::read_to_string(root.join("native/00000.log")).unwrap_or_default();
        let ares_log = fs::read_to_string(root.join("ares/00000.log")).unwrap_or_default();
        assert_eq!(native_log, expected_log, "{name}: Native log");
        assert_eq!(ares_log, expected_log, "{name}: Ares log");
    }
}

#[test]
fn plain_slice_of_a_project_with_missing_texture_data_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = broken_cases()
        .into_iter()
        .find(|(name, _, _)| *name == "missing-json")
        .unwrap()
        .1;
    let root = runner.work_dir().join("texture-displacement-slice");
    fs::create_dir_all(&root).unwrap();
    let run = |bin: &Path, label: &str| {
        let cwd = root.join(label);
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), &input).unwrap();
        let output = Command::new(bin)
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--slice", "1", "--outputdir", "out", "input.3mf"])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{label} slice failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let gcode = fs::read_to_string(cwd.join("out/plate_1.gcode")).unwrap();
        let result: serde_json::Value =
            serde_json::from_slice(&fs::read(cwd.join("out/result.json")).unwrap()).unwrap();
        let triangles = result["sliced_plates"][0]["triangle_count"]
            .as_u64()
            .unwrap();
        let warnings = result["sliced_plates"][0]["warning_message"]
            .as_str()
            .unwrap()
            .to_owned();
        let layers = gcode
            .lines()
            .filter(|line| *line == "; CHANGE_LAYER")
            .count();
        (gcode, triangles, warnings, layers)
    };
    let native = run(runner.bin(), "native");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(ares.1, native.1, "triangle_count");
    assert_eq!(ares.2, native.2, "warning_message");
    assert_eq!(ares.3, native.3, "layer count");
    assert!(!ares.0.is_empty(), "slice produced G-code");
    assert_eq!(
        fs::read_to_string(root.join("ares/00000.log")).unwrap_or_default(),
        "Missing texture displacement data: Metadata/texture_displacement/104.json\n"
    );
}

/// A saved project with one painted texture-displacement layer on one of two
/// objects (paint_texture_0, Metadata/model_settings.config metadata,
/// Metadata/texture_displacement/<id>.json and <id>_0.png). Native resaves it
/// with fresh volume ObjectBase ids, rewriting the JSON path_in_3mf and the
/// archive member names; the JSON payload, PNG bytes and triangle paint codes
/// are otherwise identical.
#[test]
fn unsliced_saved_texture_displacement_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("texture-displacement");
    assert!(
        crate::runner::repo_root()
            .join("tests/parity/saved-texture-displacement/tex-ref.3mf")
            .is_file()
    );
    check(&runner, &root, SEED);
}

#[test]
fn saved_presets_route_keeps_texture_displacement() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("texture-displacement-presets");
    let presets: [(&str, &[u8]); 4] = [
        (
            "machine.json",
            include_bytes!("../../../../../tests/parity/cli-saved-project-family/machine.json"),
        ),
        (
            "process.json",
            include_bytes!("../../../../../tests/parity/cli-saved-project-family/process.json"),
        ),
        (
            "pla.json",
            include_bytes!("../../../../../tests/parity/cli-saved-project-family/pla.json"),
        ),
        (
            "petg.json",
            include_bytes!("../../../../../tests/parity/cli-saved-project-family/petg.json"),
        ),
    ];
    let args = [
        "--load-settings",
        "machine.json;process.json",
        "--load-filaments",
        "pla.json;petg.json",
        "--arrange",
        "0",
        "--export-3mf",
        "export.3mf",
        "input.3mf",
    ];
    let run = |bin: &Path, label: &str| {
        let cwd = root.join(label);
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("input.3mf"), SEED).unwrap();
        for (name, bytes) in presets {
            fs::write(cwd.join(name), bytes).unwrap();
        }
        let output = Command::new(bin)
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{label}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        archive_members(&cwd.join("export.3mf"))
    };
    let native = run(runner.bin(), "native");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
}

#[test]
fn assembled_saved_project_keeps_texture_displacement() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("texture-displacement-assemble");
    let args = [
        "--assemble",
        "--arrange",
        "1",
        "--export-3mf",
        "export.3mf",
        "input.3mf",
    ];
    let run = |bin: &Path, label: &str| {
        let cwd = root.join(label);
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("input.3mf"), SEED).unwrap();
        let output = Command::new(bin)
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{label}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        archive_members(&cwd.join("export.3mf"))
    };
    let native = run(runner.bin(), "native");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
}
