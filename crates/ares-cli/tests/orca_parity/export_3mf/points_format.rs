use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::archive_members;
use crate::{OrcaRunner, runner::repo_root};

const SETTINGS: &str = "Metadata/project_settings.config";
const ONE_OBJECT: &str = "tests/parity/bbl-layer-object-labels/one-object.3mf";

#[test]
fn stored_points_entries_are_written_trimmed_on_saved_export() {
    let input = fs::read(repo_root().join(ONE_OBJECT)).unwrap();
    let edited = rewrite_project(&input, |name, text| {
        if name != SETTINGS {
            return text.to_owned();
        }
        let mut config: Value = serde_json::from_str(text).unwrap();
        config["printable_area"] = json!(["0x0", "256x0", "256x256", "0x256 "]);
        config["bed_exclude_area"] = json!(["0x0", "18x0 ", "18x28", "0x28 "]);
        config["extruder_offset"] = json!(["0x2 "]);
        config["extruder_printable_area"] = json!(["0x0,256x0,256x256,0x256 "]);
        serde_json::to_string(&config).unwrap()
    });
    let Some((native, ares)) = export_pair("points-format", &edited) else {
        return;
    };
    for (key, expected) in [
        (
            "printable_area",
            json!(["0x0", "256x0", "256x256", "0x256"]),
        ),
        ("bed_exclude_area", json!(["0x0", "18x0", "18x28", "0x28"])),
        ("extruder_offset", json!(["0x2"])),
        (
            "extruder_printable_area",
            json!(["0x0,256x0,256x256,0x256"]),
        ),
    ] {
        assert_eq!(native.get(key), Some(&expected), "Native {key}");
        assert_eq!(ares.get(key), Some(&expected), "Ares {key}");
    }
}

fn export_pair(tag: &str, input: &[u8]) -> Option<(Value, Value)> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let root = runner.work_dir().join(format!("points-format/{tag}"));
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
