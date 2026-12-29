use std::fs;
use std::path::Path;
use std::process::Command;

#[cfg(target_os = "linux")]
use self::plain_multi_support::{export, presets, zip_members, zip_write};
use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};
#[cfg(target_os = "linux")]
use crate::{load_settings_cli::banner_normalized, native_wall_clock::result_comparison_bytes};

#[test]
fn unsliced_plain_multi_mesh_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = runner.work_dir();
    fs::copy(
        repo_root().join("tests/parity/export-stl-plain-raw/multi.3mf"),
        dir.join("multi.3mf"),
    )
    .unwrap();
    let path = dir.join("export.3mf");
    let invoke = |bin: &Path| {
        Command::new(bin)
            .current_dir(dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--export-3mf", "export.3mf", "multi.3mf"])
            .output()
            .unwrap()
    };
    let native = invoke(runner.bin());
    assert!(
        native.status.success(),
        "Native export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&native.stderr)
    );
    let expected = sorted_object_block(archive_members(&path));
    fs::remove_file(&path).unwrap();
    let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")));
    assert!(
        ares.status.success(),
        "export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_archive_members(
        &expected,
        &sorted_object_block(archive_members(&path)),
        &path,
    );
}

/// Split object members are written by a parallel loop upstream
/// (`bbs_3mf.cpp:7472`), so sort only that block; the model-settings
/// object records are compared unordered by `object_record_permutation`
/// inside `compare_archive_members`, and everything else stays strict.
fn sorted_object_block(mut members: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    let mut block: Vec<(String, Vec<u8>)> = members
        .iter()
        .filter(|(name, _)| name.starts_with("3D/Objects/"))
        .cloned()
        .collect();
    block.sort_by(|left, right| left.0.cmp(&right.0));
    let mut block = block.into_iter();
    for member in &mut members {
        if member.0.starts_with("3D/Objects/") {
            *member = block.next().expect("object member count");
        }
    }
    members
}

#[cfg(target_os = "linux")]
#[path = "dual_nozzle_presets.rs"]
mod dual_nozzle_presets;
#[cfg(target_os = "linux")]
#[path = "embedded_presets.rs"]
mod embedded_presets;
#[cfg(target_os = "linux")]
#[path = "export_route_parity.rs"]
mod export_route_parity;
#[cfg(target_os = "linux")]
#[path = "legacy_ini.rs"]
mod legacy_ini;
#[cfg(target_os = "linux")]
#[path = "multi_second_routes.rs"]
mod multi_second_routes;
#[cfg(target_os = "linux")]
#[path = "obj_export_routes.rs"]
mod obj_export_routes;
#[cfg(target_os = "linux")]
#[path = "object_options.rs"]
mod object_options;
#[cfg(target_os = "linux")]
#[path = "option_matrix.rs"]
mod option_matrix;
#[cfg(target_os = "linux")]
#[path = "option_rows.rs"]
mod option_rows;
#[cfg(target_os = "linux")]
#[path = "plain_bbl_grounding.rs"]
mod plain_bbl_grounding;
#[cfg(target_os = "linux")]
#[path = "plain_ensure_on_bed.rs"]
mod plain_ensure_on_bed;
#[cfg(target_os = "linux")]
#[path = "plain_multi_routes.rs"]
mod plain_multi_routes;
#[cfg(target_os = "linux")]
#[path = "plain_multi_support.rs"]
mod plain_multi_support;
#[cfg(target_os = "linux")]
#[path = "plain_slice_foreign.rs"]
mod plain_slice_foreign;
#[cfg(target_os = "linux")]
#[path = "plain_slice_routes.rs"]
mod plain_slice_routes;
#[cfg(target_os = "linux")]
#[path = "plate_failures.rs"]
mod plate_failures;
#[cfg(target_os = "linux")]
#[path = "route_regressions.rs"]
mod route_regressions;
#[cfg(target_os = "linux")]
#[path = "saved_metadata_routes.rs"]
mod saved_metadata_routes;
#[cfg(target_os = "linux")]
#[path = "slice_orient_routes.rs"]
mod slice_orient_routes;

#[cfg(target_os = "linux")]
fn component_twice_3mf() -> Vec<u8> {
    let mut members = zip_members(
        &fs::read(repo_root().join("tests/parity/export-stl-plain-raw/plain.3mf")).unwrap(),
    );
    for (name, bytes) in &mut members {
        if name == "3D/3dmodel.model" {
            *bytes = br#"<?xml version="1.0" encoding="UTF-8"?><model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><metadata name="Application">BambuStudio-2.4.0</metadata><resources><object id="1" name="cube" type="model"><mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="10" y="0" z="0"/><vertex x="10" y="10" z="0"/><vertex x="0" y="10" z="0"/><vertex x="0" y="0" z="10"/><vertex x="10" y="0" z="10"/><vertex x="10" y="10" z="10"/><vertex x="0" y="10" z="10"/></vertices><triangles><triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="3" v3="2"/><triangle v1="4" v2="5" v3="6"/><triangle v1="4" v2="6" v3="7"/><triangle v1="0" v2="1" v3="5"/><triangle v1="0" v2="5" v3="4"/><triangle v1="1" v2="2" v3="6"/><triangle v1="1" v2="6" v3="5"/><triangle v1="2" v2="3" v3="7"/><triangle v1="2" v2="7" v3="6"/><triangle v1="3" v2="0" v3="4"/><triangle v1="3" v2="4" v3="7"/></triangles></mesh></object><object id="2" name="twice" type="model"><components><component objectid="1" transform="1 0 0 0 1 0 0 0 1 20 0 0"/><component objectid="1" transform="1 0 0 0 1 0 0 0 1 40 0 0"/></components></object></resources><build><item objectid="2"/></build></model>"#.to_vec();
        }
    }
    zip_write(&members)
}

#[cfg(target_os = "linux")]
fn normalized_archive(path: &Path) -> Vec<(String, Vec<u8>)> {
    use md5::{Digest, Md5};
    let mut members = archive_members(path);
    let gcode = members
        .iter()
        .find(|(name, _)| name.ends_with(".gcode"))
        .map(|(_, bytes)| banner_normalized(bytes))
        .unwrap();
    let digest = format!("{:X}", Md5::digest(&gcode)).into_bytes();
    for (name, bytes) in &mut members {
        if name.ends_with(".gcode") {
            *bytes = gcode.clone();
        } else if name.ends_with(".gcode.md5") {
            *bytes = digest.clone();
        }
    }
    members
}

#[cfg(target_os = "linux")]
#[test]
fn component_twice_source_offsets_match_native_unsliced() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("component-twice-offsets");
    let input = component_twice_3mf();
    let files: &[(&str, &[u8])] = &[("model.3mf", &input)];
    let argv = ["--export-3mf", "out.3mf", "model.3mf"];
    let base = root.join("unsliced");
    let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
    assert!(
        native.status.success(),
        "Native component export: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = export(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert!(
        ares.status.success(),
        "Ares component export: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_archive_members(
        &sorted_object_block(archive_members(&native_dir.join("out.3mf"))),
        &sorted_object_block(archive_members(&ares_dir.join("out.3mf"))),
        &ares_dir.join("out.3mf"),
    );
}

#[cfg(target_os = "linux")]
#[test]
fn component_twice_source_offsets_match_native_sliced() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("component-twice-offsets");
    let input = component_twice_3mf();
    let (settings, filament) = presets(&root);
    let argv = [
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
        "--slice",
        "0",
        "--export-3mf",
        "out.3mf",
        "model.3mf",
    ];
    let files: &[(&str, &[u8])] = &[("model.3mf", &input)];
    let base = root.join("sliced");
    let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
    assert!(
        native.status.success(),
        "Native component slice: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = export(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert!(
        ares.status.success(),
        "Ares component slice: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json differs for component slice"
    );
    compare_archive_members(
        &normalized_archive(&native_dir.join("out.3mf")),
        &normalized_archive(&ares_dir.join("out.3mf")),
        &ares_dir.join("out.3mf"),
    );
}
