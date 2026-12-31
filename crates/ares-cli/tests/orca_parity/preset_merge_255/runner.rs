use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use ares_core::{
    ConfigOverrides, GenerationMetadata, GuiProfileSliceRequest, Placement, ProfileSliceRequest,
    SlicerContext, slice_with_profiles,
};
use serde_json::{Value, json};

use crate::{
    artifacts,
    case_support::{cli_compatible_expression_group::stage_installed_cli, cli_no_check::run},
    runner::{OrcaRunner, repo_root},
};

use super::cases::Context;

#[derive(Clone)]
pub(super) struct RowFiles {
    pub(super) kind: String,
    pub(super) name: String,
    pub(super) value: Value,
}

#[derive(Default)]
pub(super) struct OutputGcode {
    pub(super) lines: BTreeMap<String, String>,
    pub(super) diff: Option<String>,
}

pub(super) struct RunResult {
    pub(super) code: Option<i32>,
    pub(super) output: OutputGcode,
}

pub(super) struct Tools<'a> {
    pub(super) runner: &'a OrcaRunner,
    pub(super) ares_bin: &'a Path,
}

fn prepare_data(data: &Path, docs: &[RowFiles]) {
    if data.exists() {
        fs::remove_dir_all(data).unwrap();
    }
    fs::create_dir_all(data.join("user/default")).unwrap();
    std::os::unix::fs::symlink(
        repo_root().join("OrcaSlicer/resources/profiles"),
        data.join("system"),
    )
    .unwrap();
    for doc in docs {
        let path = data
            .join("user/default")
            .join(&doc.kind)
            .join(format!("{}.json", doc.name));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, serde_json::to_vec(&doc.value).unwrap()).unwrap();
    }
}

fn system_path(ctx: &Context, data: &Path, kind: &str) -> PathBuf {
    let rel = match kind {
        "machine" => ctx.machine.1,
        "process" => ctx.process.1,
        _ => ctx.filament.1,
    };
    data.join("system").join(ctx.vendor).join(rel)
}

fn argv_for(ctx: &Context, data: &Path, docs: &[RowFiles]) -> Vec<OsString> {
    let mut settings = Vec::new();
    for kind in ["machine", "process"] {
        let user = docs.iter().rev().find(|doc| doc.kind == kind);
        let path = user.map_or_else(
            || system_path(ctx, data, kind),
            |doc| {
                data.join("user/default")
                    .join(kind)
                    .join(format!("{}.json", doc.name))
            },
        );
        settings.push(path.to_string_lossy().into_owned());
    }
    let user_filament = docs.iter().rev().find(|doc| doc.kind == "filament");
    let filament = user_filament.map_or_else(
        || system_path(ctx, data, "filament"),
        |doc| {
            data.join("user/default/filament")
                .join(format!("{}.json", doc.name))
        },
    );
    vec![
        OsString::from("--datadir"),
        data.as_os_str().to_owned(),
        OsString::from("--load-settings"),
        OsString::from(settings.join(";")),
        OsString::from("--load-filaments"),
        filament.as_os_str().to_owned(),
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("cube10.stl"),
    ]
}

fn parse_gcode_bytes(text: &str) -> OutputGcode {
    let mut lines = BTreeMap::new();
    let mut diff = None;
    let mut in_block = false;
    for line in text.lines() {
        if line == "; CONFIG_BLOCK_START" {
            in_block = true;
            continue;
        }
        if line == "; CONFIG_BLOCK_END" {
            in_block = false;
            continue;
        }
        if let Some(value) = line.strip_prefix("; different_settings_to_system = ") {
            diff = Some(value.to_owned());
        }
        if in_block
            && let Some(body) = line.strip_prefix("; ")
            && let Some((key, value)) = body.split_once(" = ")
            && key != "different_settings_to_system"
        {
            lines.insert(key.to_owned(), value.to_owned());
        }
    }
    OutputGcode { lines, diff }
}

fn parse_gcode(path: &Path) -> OutputGcode {
    fs::read_to_string(path)
        .map(|text| parse_gcode_bytes(&text))
        .unwrap_or_default()
}

pub(super) fn run_cli(
    tools: &Tools<'_>,
    root: &Path,
    ctx: &Context,
    docs: &[RowFiles],
    engine: &str,
) -> RunResult {
    let data = root.join(format!("data-{engine}"));
    prepare_data(&data, docs);
    let argv = argv_for(ctx, &data, docs);
    let run_root = root.join(format!("run-{engine}"));
    let cwd = run_root.join("cwd");
    fs::create_dir_all(cwd.join("out")).unwrap();
    fs::copy(
        repo_root().join("tests/parity/cube10.stl"),
        cwd.join("cube10.stl"),
    )
    .unwrap();
    let output = run(
        if engine == "native" {
            tools.runner.bin()
        } else {
            tools.ares_bin
        },
        &run_root,
        engine,
        &argv,
    );
    RunResult {
        code: output.status.code(),
        output: parse_gcode(&run_root.join(engine).join("cwd/out/plate_1.gcode")),
    }
}

pub(super) fn setup_browser_catalog(ctx: &Context) -> String {
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let vendor = |name: &str| -> Value {
        let index: Value = serde_json::from_str(
            &fs::read_to_string(profiles.join(format!("{name}.json"))).unwrap(),
        )
        .unwrap();
        let mut files = serde_json::Map::new();
        for key in [
            "machine_model_list",
            "machine_list",
            "process_list",
            "filament_list",
        ] {
            for entry in index[key].as_array().into_iter().flatten() {
                let sub = entry["sub_path"].as_str().unwrap();
                let bytes = fs::read_to_string(profiles.join(name).join(sub)).unwrap();
                files.insert(
                    sub.to_owned(),
                    serde_json::from_str(bytes.trim_start_matches('\u{feff}')).unwrap(),
                );
            }
        }
        json!({"id": name, "index": index, "files": files})
    };
    let vendors = json!([vendor("OrcaFilamentLibrary"), vendor(ctx.vendor)]);
    serde_json::to_string(&vendors).unwrap()
}

fn browser_catalog(
    ctx: &Context,
    vendors_json: &str,
    docs: &[RowFiles],
    target_kind: &str,
) -> (String, String) {
    let imports = json!([{
        "profiles": docs.iter().map(|doc| doc.value.clone()).collect::<Vec<_>>()
    }]);
    let catalog = format!(
        "{{\"vendors\":{vendors_json},\"imports\":{}}}",
        serde_json::to_string(&imports).unwrap()
    );
    let pick = |kind: &str| {
        if kind != target_kind {
            return match kind {
                "machine" => ctx.machine.0.to_owned(),
                "process" => ctx.process.0.to_owned(),
                _ => ctx.filament.0.to_owned(),
            };
        }
        docs.iter()
            .rev()
            .find(|doc| doc.kind == kind)
            .map(|doc| doc.name.clone())
            .unwrap_or_else(|| match kind {
                "machine" => ctx.machine.0.to_owned(),
                "process" => ctx.process.0.to_owned(),
                _ => ctx.filament.0.to_owned(),
            })
    };
    let selection = json!({
        "machine": pick("machine"),
        "process": pick("process"),
        "filaments": [pick("filament")],
    });
    (catalog, selection.to_string())
}

pub(super) async fn run_browser(
    vendors_json: &str,
    ctx: &Context,
    docs: &[RowFiles],
    target_kind: &str,
) -> RunResult {
    let (catalog, selection) = browser_catalog(ctx, vendors_json, docs, target_kind);
    let input = fs::read(repo_root().join("tests/parity/cube10.stl")).unwrap();
    let overrides = ConfigOverrides::default();
    let request = ProfileSliceRequest {
        filename: "cube10.stl",
        catalog_json: &catalog,
        selection_json: &selection,
        plate: None,
        overrides: &overrides,
        placement: Placement::Center,
    };
    match slice_with_profiles(
        &input,
        GuiProfileSliceRequest(request),
        GenerationMetadata::deterministic(2026, 12, 30, 0, 0, 0),
        SlicerContext::new(0),
    )
    .await
    {
        Ok(gcode) => {
            let mut output = parse_gcode_bytes(&String::from_utf8_lossy(&gcode));
            if output.diff.is_none() {
                output.diff = Some(";;".to_owned());
            }
            RunResult {
                code: Some(0),
                output,
            }
        }
        Err(_) => RunResult {
            code: None,
            output: OutputGcode::default(),
        },
    }
}

pub(super) fn compare(
    route: &str,
    label: &str,
    native: &RunResult,
    ares: &RunResult,
    skip: &[&str],
) -> Vec<String> {
    let mut failures = Vec::new();
    if native.code != ares.code {
        failures.push(format!(
            "{route} {label}: exit native={:?} ares={:?}",
            native.code, ares.code
        ));
    }
    let keys: BTreeSet<&String> = native
        .output
        .lines
        .keys()
        .chain(ares.output.lines.keys())
        .collect();
    let mut differing = Vec::new();
    for key in keys {
        if skip.contains(&key.as_str()) {
            continue;
        }
        if native.output.lines.get(key) != ares.output.lines.get(key) {
            differing.push(key.clone());
        }
    }
    if !differing.is_empty() {
        let shown: Vec<_> = differing
            .iter()
            .take(8)
            .map(|key| {
                (
                    key,
                    native.output.lines.get(key),
                    ares.output.lines.get(key),
                )
            })
            .collect();
        failures.push(format!(
            "{route} {label}: settings differ (key, native, ares)={shown:?} ({} total)",
            differing.len()
        ));
    }
    if native.output.diff != ares.output.diff {
        failures.push(format!(
            "{route} {label}: diff column native={:?} ares={:?}",
            native.output.diff, ares.output.diff
        ));
    }
    failures
}

pub(super) fn root(prefix: &str) -> PathBuf {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

pub(super) fn stage_cli(root: &Path) -> PathBuf {
    stage_installed_cli(root)
}
