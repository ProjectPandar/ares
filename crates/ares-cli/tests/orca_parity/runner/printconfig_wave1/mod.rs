#![cfg(target_os = "linux")]

mod negative_region_overrides;
mod nonnullable_enum_nil;
mod scalar_int_max_validation;
mod typed_legacy_imex_obsolete;

use crate::runner::native_command::Command;
use std::process::Output;
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Map, Value};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{OrcaRunner, repo_root};

pub(super) type SettingsPatch<'a> = &'a dyn Fn(&mut Map<String, Value>);

pub(super) fn base_control_3mf() -> Vec<u8> {
    fs::read(repo_root().join("tests/parity/seam-rear/control.3mf")).unwrap()
}

#[derive(Default)]
pub(super) struct ProjectPatch<'a> {
    pub(super) project_settings: Option<SettingsPatch<'a>>,
    pub(super) object_metadata: &'a [(&'a str, &'a str)],
    pub(super) part_metadata: &'a [(&'a str, &'a str)],
    pub(super) layer_ranges_xml: Option<&'a str>,
}

fn patch_model_settings(bytes: Vec<u8>, patch: &ProjectPatch<'_>) -> Vec<u8> {
    if patch.object_metadata.is_empty() && patch.part_metadata.is_empty() {
        return bytes;
    }
    let mut text = String::from_utf8(bytes).unwrap();
    if !patch.object_metadata.is_empty() {
        let insert = patch
            .object_metadata
            .iter()
            .map(|(k, v)| format!("\n    <metadata key=\"{k}\" value=\"{v}\"/>"))
            .collect::<String>();
        text = text.replacen(
            "<metadata key=\"extruder\" value=\"1\"/>",
            &format!("<metadata key=\"extruder\" value=\"1\"/>{insert}"),
            1,
        );
    }
    if !patch.part_metadata.is_empty() {
        let insert = patch
            .part_metadata
            .iter()
            .map(|(k, v)| format!("\n      <metadata key=\"{k}\" value=\"{v}\"/>"))
            .collect::<String>();
        text = text.replacen(
            "<metadata key=\"source_offset_z\" value=\"7.5\"/>",
            &format!("<metadata key=\"source_offset_z\" value=\"7.5\"/>{insert}"),
            1,
        );
    }
    text.into_bytes()
}

fn patch_entry(name: &str, bytes: Vec<u8>, patch: &ProjectPatch<'_>) -> Vec<u8> {
    if name == "Metadata/project_settings.config"
        && let Some(edit) = patch.project_settings
    {
        let mut value: Value = serde_json::from_slice(&bytes).unwrap();
        edit(value.as_object_mut().unwrap());
        return serde_json::to_vec_pretty(&value).unwrap();
    }
    if name == "Metadata/model_settings.config" {
        return patch_model_settings(bytes, patch);
    }
    bytes
}

pub(super) fn mutate_control_3mf(patch: ProjectPatch<'_>) -> Vec<u8> {
    let base = base_control_3mf();
    let mut reader = ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut entry = reader.by_index(index).unwrap();
            let name = entry.name().to_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            let bytes = patch_entry(&name, bytes, &patch);
            writer
                .start_file(name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(&bytes).unwrap();
        }
        if let Some(xml) = patch.layer_ranges_xml {
            writer
                .start_file(
                    "Metadata/layer_config_ranges.xml",
                    SimpleFileOptions::default(),
                )
                .unwrap();
            writer.write_all(xml.as_bytes()).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

pub(super) struct CliRun {
    pub(super) output: Output,
    pub(super) out_dir: std::path::PathBuf,
}

pub(super) fn run_both(
    runner: &OrcaRunner,
    label: &str,
    input_bytes: &[u8],
    args_fn: impl Fn(&Path, &Path) -> Vec<String>,
) -> (CliRun, CliRun) {
    let dir = runner.work.join(label);
    fs::create_dir_all(&dir).unwrap();
    let input = dir.join("input.3mf");
    fs::write(&input, input_bytes).unwrap();

    let native_out = dir.join("native-out");
    let ares_out = dir.join("ares-out");
    fs::create_dir_all(&native_out).unwrap();
    fs::create_dir_all(&ares_out).unwrap();

    let native_args = args_fn(&input, &native_out);
    let mut native_cmd = Command::new(runner.bin());
    native_cmd.args(&native_args).current_dir(&dir);
    let native_output = native_cmd.output().unwrap();

    let ares_args = args_fn(&input, &ares_out);
    let mut ares_cmd = Command::new(env!("CARGO_BIN_EXE_ares"));
    ares_cmd.args(&ares_args).current_dir(&dir);
    let ares_output = ares_cmd.output().unwrap();

    (
        CliRun {
            output: native_output,
            out_dir: native_out,
        },
        CliRun {
            output: ares_output,
            out_dir: ares_out,
        },
    )
}

pub(super) fn normalized_result_json(out_dir: &Path) -> Option<Value> {
    let path = out_dir.join("result.json");
    let text = fs::read_to_string(path).ok()?;
    let mut value: Value = serde_json::from_str(&text).unwrap();
    let Some(obj) = value.as_object_mut() else {
        return Some(value);
    };
    obj.remove("prepare_time");
    obj.remove("export_time");
    let Some(plates) = obj.get_mut("sliced_plates").and_then(Value::as_array_mut) else {
        return Some(value);
    };
    for plate in plates.iter_mut().filter_map(Value::as_object_mut) {
        plate.remove("sliced_time");
        plate.remove("sliced_time_with_cache");
    }
    Some(value)
}
