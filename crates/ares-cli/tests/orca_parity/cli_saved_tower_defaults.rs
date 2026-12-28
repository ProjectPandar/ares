//! Saved projects without tower keys still use the FullPrintConfig tower
//! defaults where upstream does, and do not materialize them elsewhere.

#[path = "cli_saved_tower_defaults/empty_plate_tower.rs"]
mod empty_plate_tower;

use std::{fs, path::Path, process::Command};

use serde_json::Value;
use zip::{ZipWriter, write::SimpleFileOptions};

use crate::{artifacts, runner::OrcaRunner};

const SAVED: &[u8] =
    include_bytes!("../../../../tests/parity/interface-shells/two-region-prism.3mf");
const BELT: &[u8] =
    include_bytes!("../../../../tests/parity/belt-placement/ir3-v2-distinct-objects-two-slots.3mf");

fn rewrite(source: &[u8], output: &Path, edit: impl FnOnce(&mut Vec<(String, Vec<u8>)>)) {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(source)).unwrap();
    let mut members: Vec<(String, Vec<u8>)> = (0..archive.len())
        .map(|index| {
            let mut file = archive.by_index(index).unwrap();
            let mut bytes = Vec::new();
            std::io::Read::read_to_end(&mut file, &mut bytes).unwrap();
            (file.name().to_owned(), bytes)
        })
        .collect();
    edit(&mut members);
    let mut archive = ZipWriter::new(fs::File::create(output).unwrap());
    for (name, bytes) in members {
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut archive, &bytes).unwrap();
    }
    archive.finish().unwrap();
}

fn remove_settings(members: &mut [(String, Vec<u8>)], keys: &[&str]) {
    for (name, bytes) in members.iter_mut() {
        if name == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(bytes).unwrap();
            for key in keys {
                config.as_object_mut().unwrap().remove(*key);
            }
            *bytes = serde_json::to_vec(&config).unwrap();
        }
    }
}

fn strip_bbl_metadata(members: &mut [(String, Vec<u8>)]) {
    for (name, bytes) in members.iter_mut() {
        if name == "3D/3dmodel.model" {
            *bytes = String::from_utf8(bytes.clone())
                .unwrap()
                .lines()
                .filter(|line| {
                    !line.contains("name=\"Application\"") && !line.contains("OrcaSlicer")
                })
                .collect::<Vec<_>>()
                .join("\n")
                .into_bytes();
        }
    }
}

fn compare_export_settings(
    name: &str,
    source: &[u8],
    edit: impl FnOnce(&mut Vec<(String, Vec<u8>)>),
    extra: &[&str],
    exact_settings: bool,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-saved-tower-defaults-{name}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    rewrite(source, &input, edit);
    let run = |side: &str, bin: &Path| {
        let cwd = root.join(side);
        fs::create_dir_all(cwd.join("out")).unwrap();
        let mut args = vec!["--debug", "0", "--export-settings", "out/settings.json"];
        args.extend_from_slice(extra);
        let output = crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(&cwd)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(args)
                .arg(&input),
        );
        (cwd, output)
    };
    let (native_cwd, native) = run("native", runner.bin());
    let (ares_cwd, ares) = run("ares", Path::new(env!("CARGO_BIN_EXE_ares")));
    assert_eq!(native.status.code(), Some(0), "{name}: {root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{name}: {root:?}");
    assert_eq!(ares.stdout, native.stdout, "{name}: {root:?}");
    assert_eq!(ares.stderr, native.stderr, "{name}: {root:?}");
    assert_eq!(
        crate::native_wall_clock::result_comparison_bytes(
            &fs::read(ares_cwd.join("result.json")).unwrap()
        ),
        crate::native_wall_clock::result_comparison_bytes(
            &fs::read(native_cwd.join("result.json")).unwrap()
        ),
        "result.json differs: {name}: {root:?}"
    );
    let native_settings = fs::read(native_cwd.join("out/settings.json")).unwrap();
    let ares_settings = fs::read(ares_cwd.join("out/settings.json")).unwrap();
    if exact_settings {
        assert_eq!(
            ares_settings, native_settings,
            "settings differ: {name}: {root:?}"
        );
    } else {
        let native: Value = serde_json::from_slice(&native_settings).unwrap();
        let ares: Value = serde_json::from_slice(&ares_settings).unwrap();
        for key in ["wipe_tower_x", "wipe_tower_y"] {
            assert_eq!(
                ares.get(key),
                native.get(key),
                "{key} differs: {name}: {root:?}"
            );
        }
    }
}

#[test]
fn saved_project_without_tower_keys_prime_tower_enabled_matches_native() {
    compare_export_settings(
        "two-filaments-enabled",
        SAVED,
        |members| {
            remove_settings(
                members,
                &["wipe_tower_x", "wipe_tower_y", "bed_exclude_area"],
            );
            for (name, bytes) in members.iter_mut() {
                if name == "Metadata/project_settings.config" {
                    let mut config: Value = serde_json::from_slice(bytes).unwrap();
                    config["enable_prime_tower"] = Value::String("1".to_owned());
                    *bytes = serde_json::to_vec(&config).unwrap();
                }
            }
        },
        &[],
        true,
    );
}

#[test]
fn saved_project_without_tower_keys_prime_tower_disabled_matches_native() {
    compare_export_settings(
        "two-filaments-disabled",
        SAVED,
        |members| {
            remove_settings(
                members,
                &["wipe_tower_x", "wipe_tower_y", "bed_exclude_area"],
            );
            for (name, bytes) in members.iter_mut() {
                if name == "Metadata/project_settings.config" {
                    let mut config: Value = serde_json::from_slice(bytes).unwrap();
                    config["enable_prime_tower"] = Value::String("0".to_owned());
                    *bytes = serde_json::to_vec(&config).unwrap();
                }
            }
        },
        &[],
        true,
    );
}

#[test]
fn belt_project_without_tower_keys_matches_native() {
    compare_export_settings(
        "belt-two-filaments",
        BELT,
        |members| {
            remove_settings(
                members,
                &["wipe_tower_x", "wipe_tower_y", "bed_exclude_area"],
            )
        },
        &[],
        true,
    );
}

#[test]
fn non_bbl_project_without_tower_keys_larger_bed_matches_native() {
    compare_export_settings(
        "non-bbl-larger-bed",
        SAVED,
        |members| {
            remove_settings(members, &["wipe_tower_x", "wipe_tower_y"]);
            strip_bbl_metadata(members);
        },
        &["--printable-area", "0x0,300x0,300x300,0x300"],
        false,
    );
}
