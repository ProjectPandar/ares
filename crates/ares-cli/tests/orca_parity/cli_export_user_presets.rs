#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::{
    cli_no_check::{inventory, run},
    export_3mf::archive_members,
};
use crate::{OrcaRunner, artifacts, native_wall_clock::result_comparison_bytes, runner::repo_root};

#[path = "cli_user_preset_bundles.rs"]
mod cli_user_preset_bundles;

#[path = "cli_binary_preset_cache.rs"]
mod cli_binary_preset_cache;

#[path = "cli_preset_names.rs"]
mod cli_preset_names;

#[path = "cli_untyped_presets.rs"]
mod cli_untyped_presets;

#[derive(Clone, Copy)]
enum Source {
    Selected,
    ParentlessPrinter,
    Untyped,
    Copy,
    WrongFolder,
    MissingSystem,
}

#[test]
fn stl_to_project() {
    compare(false, &["--export-3mf", "out/model.3mf"], Source::Selected);
}
#[test]
fn saved_to_project() {
    compare(true, &["--export-3mf", "out/model.3mf"], Source::Selected);
}
#[test]
fn stl_to_settings() {
    compare(
        false,
        &["--export-settings", "out/settings.json"],
        Source::Selected,
    );
}
#[test]
fn saved_to_settings() {
    compare(
        true,
        &["--export-settings", "out/settings.json"],
        Source::Selected,
    );
}
#[test]
fn saved_user_process_with_parentless_printer() {
    compare(
        true,
        &["--export-settings", "out/settings.json"],
        Source::ParentlessPrinter,
    );
}
#[test]
fn stl_to_stdout() {
    compare(false, &["--export-settings", "-"], Source::Selected);
}
#[test]
fn saved_to_stdout() {
    compare(true, &["--export-settings", "-"], Source::Selected);
}
#[test]
fn stl_arranged() {
    compare(false, &["--export-stl"], Source::Selected);
}
#[test]
fn stls_arranged() {
    compare(false, &["--export-stls", "out/plural"], Source::Selected);
}
#[test]
fn saved_to_stl() {
    compare(true, &["--export-stl"], Source::Selected);
}
#[test]
fn saved_to_stls() {
    compare(true, &["--export-stls", "out/plural"], Source::Selected);
}
#[test]
fn stl_info() {
    compare(false, &["--info"], Source::Selected);
}
#[test]
fn saved_info() {
    compare(true, &["--info"], Source::Selected);
}
#[test]
fn project_rejects_external_copy() {
    compare(false, &["--export-3mf", "out/model.3mf"], Source::Copy);
}
#[test]
fn saved_project_rejects_wrong_folder() {
    compare(
        true,
        &["--export-3mf", "out/model.3mf"],
        Source::WrongFolder,
    );
}
#[test]
fn settings_require_system_directory() {
    compare(
        false,
        &["--export-settings", "out/settings.json"],
        Source::MissingSystem,
    );
}
#[test]
fn saved_settings_reject_external_copy() {
    compare(
        true,
        &["--export-settings", "out/settings.json"],
        Source::Copy,
    );
}
#[test]
fn stl_rejects_external_copy() {
    compare(false, &["--export-stl"], Source::Copy);
}
#[test]
fn stls_reject_wrong_folder() {
    compare(true, &["--export-stls", "out/plural"], Source::WrongFolder);
}
#[test]
fn info_rejects_external_copy() {
    compare(false, &["--info"], Source::Copy);
}
#[test]
fn saved_info_requires_system_directory() {
    compare(true, &["--info"], Source::MissingSystem);
}
#[test]
fn untyped_stl_to_project() {
    compare(false, &["--export-3mf", "out/model.3mf"], Source::Untyped);
}
#[test]
fn untyped_saved_to_settings() {
    compare(
        true,
        &["--export-settings", "out/settings.json"],
        Source::Untyped,
    );
}
#[test]
fn untyped_saved_to_stl() {
    compare(true, &["--export-stl"], Source::Untyped);
}
#[test]
fn untyped_stl_info() {
    compare(false, &["--info"], Source::Untyped);
}

fn collection(data: &Path, fixtures: &Path, source: Source) -> [PathBuf; 3] {
    let user = data.join("user/chosen");
    fs::create_dir_all(user.join("print")).unwrap();
    if !matches!(source, Source::MissingSystem) {
        fs::create_dir(data.join("system")).unwrap();
    }
    let selected = if matches!(source, Source::WrongFolder) {
        "other"
    } else {
        "chosen"
    };
    fs::write(
        data.join("OrcaSlicer.conf"),
        json!({"app":{"preset_folder":selected}}).to_string(),
    )
    .unwrap();
    let mut paths = [
        ("machine", "machine.json"),
        ("process", "process.json"),
        ("filament", "compatible-filament-0.json"),
    ]
    .map(|(kind, name)| {
        let dir = user.join(kind);
        fs::create_dir_all(dir.join("base")).unwrap();
        let mut base: Value =
            serde_json::from_slice(&fs::read(fixtures.join(name)).unwrap()).unwrap();
        base["version"] = "2.5.0".into();
        base["from"] = "user".into();
        if kind == "process" {
            base["wall_loops"] = "4".into();
        }
        let parent = if kind == "machine" {
            base["name"].as_str().unwrap()
        } else {
            "root"
        };
        let parent_file = dir.join(format!("base/{parent}.json"));
        fs::write(&parent_file, base.to_string()).unwrap();
        if kind == "machine" && matches!(source, Source::ParentlessPrinter) {
            return parent_file;
        }
        let mut child = json!({
            "name":base["name"], "type":kind, "inherits":parent,
            "from":"user", "version":"2.5.0"
        });
        if kind == "filament" {
            child["filament_id"] = base["filament_id"].clone();
        }
        if matches!(source, Source::Untyped) {
            child.as_object_mut().unwrap().remove("type");
        }
        let file = dir.join("child.json");
        fs::write(&file, child.to_string()).unwrap();
        file
    });
    if matches!(source, Source::Copy) {
        let external = data.join("copy.json");
        fs::copy(&paths[0], &external).unwrap();
        paths[0] = external;
    }
    paths
}

fn compare(saved: bool, action: &[&str], source: Source) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("export-user-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let fixtures = repo_root().join("tests/parity/validation/load-settings-3mf");
    let data = root.join("data");
    let [machine, process, filament] = collection(&data, &fixtures, source);
    let model = if saved {
        fixtures.join("compatible-input.3mf")
    } else {
        repo_root().join("tests/parity/cube10.stl")
    };
    let mut args: Vec<OsString> = vec![
        "--load-settings".into(),
        format!("{};{}", machine.display(), process.display()).into(),
        "--load-filaments".into(),
        filament.into(),
    ];
    args.extend(action.iter().map(OsString::from));
    args.extend(["--datadir".into(), data.into(), model.into()]);
    fs::write(root.join("argv"), format!("{args:?}\n")).unwrap();
    let observe = |bin: &Path, engine: &str| {
        let output = run(bin, &root, engine, &args);
        let cwd = root.join(engine).join("cwd");
        let success = matches!(
            source,
            Source::Selected | Source::ParentlessPrinter | Source::Untyped
        );
        assert_eq!(
            output.status.code(),
            Some(if success { 0 } else { 251 }),
            "{cwd:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report = result_comparison_bytes(&fs::read(cwd.join("result.json")).unwrap());
        let entries = inventory(&cwd)
            .into_iter()
            .filter(|p| p != "00000.log")
            .collect::<Vec<_>>();
        let product = if !success {
            assert_eq!(entries, ["out/", "result.json"], "{cwd:?}");
            assert!(String::from_utf8_lossy(&output.stderr).contains("can not resolve preset"));
            output.stdout
        } else {
            assert!(output.stderr.is_empty(), "{cwd:?}");
            match action {
                ["--export-3mf", file] => {
                    let members = archive_members(&cwd.join(file));
                    let (_, bytes) = members
                        .iter()
                        .find(|(name, _)| name == "Metadata/project_settings.config")
                        .unwrap();
                    settings(bytes)
                }
                ["--export-settings", "-"] => settings(&output.stdout),
                ["--export-settings", file] => settings(&fs::read(cwd.join(file)).unwrap()),
                ["--export-stl"] => fs::read(cwd.join("stl/obj_1_cube10.stl")).unwrap(),
                ["--export-stls", dir] => fs::read(cwd.join(dir).join("obj_1_cube10.stl")).unwrap(),
                ["--info"] => output.stdout,
                _ => unreachable!(),
            }
        };
        assert!(!product.is_empty(), "{cwd:?}");
        (entries, report, output.stderr, product)
    };
    let native = observe(runner.bin(), "native");
    let ares = observe(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(ares, native, "{root:?}");
}

fn settings(bytes: &[u8]) -> Vec<u8> {
    let doc: Value = serde_json::from_slice(bytes).unwrap();
    assert_eq!(doc["wall_loops"], "4");
    assert_eq!(doc["filament_ids"], json!(["GFL99"]));
    let keys = [
        "wall_loops",
        "printer_settings_id",
        "print_settings_id",
        "filament_settings_id",
        "filament_ids",
        "inherits_group",
        "printable_area",
        "layer_height",
        "filament_type",
    ];
    serde_json::to_vec(&keys.map(|key| &doc[key])).unwrap()
}
