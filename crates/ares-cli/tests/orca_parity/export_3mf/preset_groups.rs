use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use super::archive_members;
use crate::{OrcaRunner, runner::repo_root};

const SETTINGS: &str = "Metadata/project_settings.config";

#[test]
fn absent_preset_group_columns_are_created_on_saved_export() {
    for path in ["tests/parity/undo-extruder-above-count/x1c-cube-extruder-3-of-2.3mf"] {
        let input = fs::read(repo_root().join(path)).unwrap();
        let Some((native, ares)) = export_pair("preset-groups", &input) else {
            return;
        };
        for key in ["inherits_group", "different_settings_to_system"] {
            assert_eq!(
                native.get(key),
                Some(&json!(["", "", "", ""])),
                "Native {key} {path}"
            );
            assert_eq!(
                ares.get(key),
                Some(&json!(["", "", "", ""])),
                "Ares {key} {path}"
            );
        }
        assert_eq!(ares, native, "whole settings {path}");
    }
}

fn export_pair(tag: &str, input: &[u8]) -> Option<(Value, Value)> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let root = runner.work_dir().join(format!("preset-groups/{tag}"));
    let native = export_settings(&runner, &root, "native", input);
    let ares = export_settings(&runner, &root, "ares", input);
    Some((native, ares))
}

fn export_settings(runner: &OrcaRunner, root: &Path, label: &str, input: &[u8]) -> Value {
    let cwd = root.join(label);
    fs::create_dir_all(&cwd).unwrap();
    fs::write(cwd.join("saved.3mf"), input).unwrap();
    let bin = if label == "native" {
        runner.bin().to_path_buf()
    } else {
        Path::new(env!("CARGO_BIN_EXE_ares")).to_path_buf()
    };
    let result = crate::runner::native_command::output(
        std::process::Command::new(&bin)
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--export-3mf", "export.3mf", "saved.3mf"]),
    );
    assert!(
        result.status.success(),
        "{bin:?} failed in {cwd:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let members = archive_members(&cwd.join("export.3mf"));
    let (_, settings) = members.iter().find(|(name, _)| name == SETTINGS).unwrap();
    serde_json::from_slice(settings).unwrap()
}
