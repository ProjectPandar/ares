//! Saved-project flush-matrix preparation before bed recenter and the
//! short nozzle-volume-type dataset fallback (`OrcaSlicer.cpp:3866-4022`).

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn profiles() -> PathBuf {
    repo_root().join("OrcaSlicer/resources/profiles")
}

fn rewrite_settings(input: &Path, output: &Path, mut edit: impl FnMut(&mut serde_json::Value)) {
    let bytes = fs::read(input).unwrap();
    let mut reader = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut member = reader.by_index(index).unwrap();
            let name = member.name().to_owned();
            let mut data = Vec::new();
            member.read_to_end(&mut data).unwrap();
            if name == "Metadata/project_settings.config" {
                let mut value: serde_json::Value = serde_json::from_slice(&data).unwrap();
                edit(&mut value);
                data = serde_json::to_vec(&value).unwrap();
            }
            writer
                .start_file(
                    name,
                    zip::write::SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Deflated),
                )
                .unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    fs::write(output, out.into_inner()).unwrap();
}

fn four_flush_project(root: &Path, by_object: bool) -> PathBuf {
    let input = root.join(if by_object {
        "fs-obj.3mf"
    } else {
        "four-flush.3mf"
    });
    let source = repo_root().join(
        "tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_h2c_four_flush_split_defined_xy.3mf",
    );
    if by_object {
        rewrite_settings(&source, &input, |settings| {
            settings["print_sequence"] = serde_json::json!("by object");
        });
    } else {
        fs::copy(source, &input).unwrap();
    }
    input
}

fn compare_four_flush(by_object: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(if by_object {
        "saved-h2c-four-flush-by-object-"
    } else {
        "saved-h2c-four-flush-by-layer-"
    });
    let input = four_flush_project(&root, by_object);
    let argv: Vec<OsString> = [
        "--debug".to_owned(),
        "0".to_owned(),
        "--slice".to_owned(),
        "0".to_owned(),
        "--arrange".to_owned(),
        "1".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ]
    .into_iter()
    .map(OsString::from)
    .chain([input.into_os_string()])
    .collect();
    compare_slice(&runner, &root, &argv);
}

#[test]
fn saved_h2c_four_flush_short_types_by_layer_matches_native() {
    compare_four_flush(false);
}

#[test]
fn saved_h2c_four_flush_short_types_by_object_matches_native() {
    compare_four_flush(true);
}

#[test]
fn saved_h2c_shrunk_bed_tower_uses_rebuilt_flush_matrix_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("saved-h2c-shrunk-bed-flush-");
    let input = root.join("h2c-250.3mf");
    fs::copy(
        repo_root().join("tests/parity/type1-incoming-category-purge-gap/h2c-250.3mf"),
        &input,
    )
    .unwrap();
    let machine = profiles().join("Voron/machine/Voron 2.4 300 0.4 nozzle.json");
    let process = profiles().join("Voron/process/0.20mm Standard @Voron.json");
    let filament = profiles().join("OrcaFilamentLibrary/filament/Generic PLA @System.json");
    let settings = format!("{};{}", machine.display(), process.display());
    let argv = [
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        filament.into_os_string(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}

#[test]
fn saved_mk4_shrunk_bed_tower_uses_prepared_flush_matrix_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("saved-mk4-shrunk-bed-flush-");
    let input = root.join("two-region-prism.3mf");
    fs::copy(
        repo_root().join("tests/parity/interface-shells/two-region-prism.3mf"),
        &input,
    )
    .unwrap();
    let prusa = profiles().join("Prusa");
    let machine = prusa.join("machine/Prusa MK4 0.4 nozzle.json");
    let process = prusa.join("process/0.20mm Standard @MK4.json");
    let filament = prusa.join("filament/Generic PLA @Prusa MK4.json");
    let argv = [
        "--debug".into(),
        "0".into(),
        "--load-settings".into(),
        format!("{};{}", machine.display(), process.display()).into(),
        "--load-filaments".into(),
        format!("{};{}", filament.display(), filament.display()).into(),
        "--filament-colour".into(),
        "#FF0000;#0000FF".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}
