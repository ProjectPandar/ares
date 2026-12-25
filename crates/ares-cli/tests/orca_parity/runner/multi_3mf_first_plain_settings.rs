//! First plain/foreign 3MF embedded `Metadata/project_settings.config` in
//! multi-file CLI positional lists (`OrcaSlicer.cpp:1740-1758,1995-1996,2042-2046`).
#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use serde_json::{Value, json};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::multi_3mf_plate_data::{
    PlateEdit, compare_multi_case, loaded_preset_args, mid_tower_patch, rewrite_3mf,
};
use crate::{
    artifacts,
    runner::{OrcaRunner, repo_root},
};

const NON_BBL: &str = "tests/parity/bbl-layer-object-labels/non-bbl.3mf";
const TWO_PLATES: &str = "tests/parity/validation/print-bed-two-plates.3mf";
const CUBE: &str = "tests/parity/cube10.stl";

fn fixture_dir(prefix: &str) -> PathBuf {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

fn custom_settings_patch(json: &mut Value) {
    let obj = json.as_object_mut().unwrap();
    obj.insert("sparse_infill_density".into(), json!("33%"));
    obj.insert("wall_loops".into(), json!("4"));
}

fn write_pure_geometry_3mf(source: &Path, dest: &Path) {
    let bytes = fs::read(source).unwrap();
    let mut archive = ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut writer = ZipWriter::new(fs::File::create(dest).unwrap());
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for idx in 0..archive.len() {
        let mut entry = archive.by_index(idx).unwrap();
        let name = entry.name().to_owned();
        if name.starts_with("Metadata/") {
            continue;
        }
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        writer.start_file(name, options).unwrap();
        writer.write_all(&data).unwrap();
    }
    writer.finish().unwrap();
}

#[test]
fn first_plain_3mf_without_presets_uses_embedded_settings_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = repo_root();
    let fx = fixture_dir("multi-3mf-f7-nopreset-fx-");
    let n2 = repo.join(NON_BBL);
    let cube = repo.join(CUBE);
    let foreign_mid = fx.join("foreign-mid.3mf");
    let noplate_mid = fx.join("noplate-mid.3mf");
    let foreign_cust = fx.join("foreign-cust.3mf");
    rewrite_3mf(&n2, &foreign_mid, mid_tower_patch, true, PlateEdit::Keep);
    rewrite_3mf(&n2, &noplate_mid, mid_tower_patch, true, PlateEdit::Strip);
    rewrite_3mf(
        &n2,
        &foreign_cust,
        custom_settings_patch,
        true,
        PlateEdit::Keep,
    );

    let a1 = args(&["--slice", "0", "--arrange", "1"]);
    let def = args(&["--slice", "0"]);
    let s1 = args(&["--slice", "1", "--arrange", "1"]);
    compare_multi_case(&runner, "f7-for-stl-a1-", &a1, &[&foreign_mid, &cube]);
    compare_multi_case(&runner, "f7-for-stl-def-", &def, &[&foreign_mid, &cube]);
    compare_multi_case(&runner, "f7-for-stl-s1-", &s1, &[&foreign_mid, &cube]);
    compare_multi_case(
        &runner,
        "f7-for-for-a1-",
        &a1,
        &[&foreign_mid, &foreign_mid],
    );
    compare_multi_case(
        &runner,
        "f7-for-noplate-a1-",
        &a1,
        &[&foreign_mid, &noplate_mid],
    );
    compare_multi_case(
        &runner,
        "f7-noplate-for-a1-",
        &a1,
        &[&noplate_mid, &foreign_mid],
    );
    compare_multi_case(&runner, "f7-noplate-stl-a1-", &a1, &[&noplate_mid, &cube]);
    compare_multi_case(&runner, "f7-cust-stl-a1-", &a1, &[&foreign_cust, &cube]);
    // Control: STL first loads no config, so both fail with exit 205.
    compare_multi_case(&runner, "f7-stl-for-nopreset-", &a1, &[&cube, &foreign_mid]);
}

#[test]
fn first_plain_3mf_with_loaded_presets_keeps_non_overridden_settings_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = repo_root();
    let fx = fixture_dir("multi-3mf-f7-ls-fx-");
    let n2 = repo.join(NON_BBL);
    let two = repo.join(TWO_PLATES);
    let cube = repo.join(CUBE);
    let foreign_mid = fx.join("foreign-mid.3mf");
    let noplate_mid = fx.join("noplate-mid.3mf");
    let two_foreign = fx.join("two-foreign.3mf");
    let foreign_cust = fx.join("foreign-cust.3mf");
    let pure_geom = fx.join("pure-geom.3mf");
    rewrite_3mf(&n2, &foreign_mid, mid_tower_patch, true, PlateEdit::Keep);
    rewrite_3mf(&n2, &noplate_mid, mid_tower_patch, true, PlateEdit::Strip);
    rewrite_3mf(&two, &two_foreign, mid_tower_patch, true, PlateEdit::Keep);
    rewrite_3mf(
        &n2,
        &foreign_cust,
        custom_settings_patch,
        true,
        PlateEdit::Keep,
    );
    write_pure_geometry_3mf(&foreign_mid, &pure_geom);

    let presets = loaded_preset_args(&repo);
    let mut ls_a1 = args(&["--slice", "0", "--arrange", "1"]);
    ls_a1.extend(presets.iter().cloned());
    let mut ls_def = args(&["--slice", "0"]);
    ls_def.extend(presets);

    compare_multi_case(&runner, "f7-ls-for-stl-a1-", &ls_a1, &[&foreign_mid, &cube]);
    compare_multi_case(
        &runner,
        "f7-ls-for-stl-def-",
        &ls_def,
        &[&foreign_mid, &cube],
    );
    compare_multi_case(
        &runner,
        "f7-ls-for-noplate-a1-",
        &ls_a1,
        &[&foreign_mid, &noplate_mid],
    );
    compare_multi_case(
        &runner,
        "f7-ls-noplate-for-a1-",
        &ls_a1,
        &[&noplate_mid, &foreign_mid],
    );
    compare_multi_case(
        &runner,
        "f7-ls-two-for-a1-",
        &ls_a1,
        &[&two_foreign, &foreign_mid],
    );
    compare_multi_case(
        &runner,
        "f7-ls-for-two-a1-",
        &ls_a1,
        &[&foreign_mid, &two_foreign],
    );
    compare_multi_case(
        &runner,
        "f7-ls-two-noplate-a1-",
        &ls_a1,
        &[&two_foreign, &noplate_mid],
    );
    compare_multi_case(
        &runner,
        "f7-ls-cust-stl-a1-",
        &ls_a1,
        &[&foreign_cust, &cube],
    );
    // Control: pure-geometry 3MF carries no project_settings.config.
    compare_multi_case(&runner, "f7-ls-pure-stl-a1-", &ls_a1, &[&pure_geom, &cube]);
}
