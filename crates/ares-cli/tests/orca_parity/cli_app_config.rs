#![cfg(target_os = "linux")]
//! `AppConfig.cpp:805-1000`, `OrcaSlicer.cpp:2088-2103`: AppConfig fallback.

use std::{ffi::OsString, fs, path::PathBuf};

use serde_json::json;

use crate::{
    OrcaRunner, artifacts,
    case_support::{
        cli_compatible_expression_group::stage_installed_cli,
        cli_no_check::{gcode, inventory, run},
    },
    native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

const SAVED: &str = "tests/parity/orca_cli_ender3.3mf";
const PROCESS_PARENT: &str = "0.20mm Standard @Creality Ender3 0.4";
const VALID_CONF: &str = "{\n    \"app\": {\n        \"preset_folder\": \"chosen\",\n        \"version\": \"2.5.0\"\n    }\n}";

pub(super) struct Case {
    root: PathBuf,
    data: PathBuf,
    child: PathBuf,
}

impl Case {
    pub(super) fn new(label: &str, conf: Option<&str>) -> Self {
        let root = tempfile::Builder::new()
            .prefix(&format!("app-config-{label}-"))
            .tempdir_in(artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let data = root.join("data");
        let system = data.join("system");
        fs::create_dir_all(&system).unwrap();
        let profiles = repo_root().join("OrcaSlicer/resources/profiles");
        for vendor in ["Creality", "OrcaFilamentLibrary"] {
            for name in [vendor.to_string(), format!("{vendor}.json")] {
                std::os::unix::fs::symlink(profiles.join(&name), system.join(&name)).unwrap();
            }
        }
        if let Some(conf) = conf {
            fs::write(data.join("OrcaSlicer.conf"), conf).unwrap();
        }
        let child = data.join("user/chosen/process/My child.json");
        fs::create_dir_all(child.parent().unwrap()).unwrap();
        fs::write(
            &child,
            json!({
                "from": "User",
                "name": "My child",
                "inherits": PROCESS_PARENT,
                "version": "2.5.0.0",
                "print_settings_id": "My child",
                "type": "process",
                "wall_loops": "5",
                "inner_wall_speed": ["33"]
            })
            .to_string(),
        )
        .unwrap();
        Self { root, data, child }
    }

    fn compare(&self, success: bool) {
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            return;
        };
        let argv: Vec<OsString> = [
            "--datadir".into(),
            self.data.clone().into_os_string(),
            "--load-settings".into(),
            self.child.clone().into_os_string(),
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            "out".into(),
            repo_root().join(SAVED).into_os_string(),
        ]
        .to_vec();
        let root = &self.root;
        fs::write(root.join("argv"), format!("{argv:?}\n")).unwrap();
        let native = run(runner.bin(), root, "native", &argv);
        assert_eq!(
            native.status.code(),
            Some(if success { 0 } else { 251 }),
            "{root:?}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        let ares = run(&stage_installed_cli(root), root, "ares", &argv);
        assert_eq!(ares, native, "{root:?}");
        let observe = |engine: &str| {
            let cwd = root.join(engine).join("cwd");
            let report = fs::read(cwd.join("out/result.json")).unwrap_or_default();
            let mut files = inventory(&cwd);
            files.retain(|name| name != "00000.log");
            (files, result_comparison_bytes(&report))
        };
        assert_eq!(observe("ares"), observe("native"), "{root:?}");
        if success {
            let read = |engine: &str| gcode(&root.join(engine).join("cwd"));
            assert!(read("ares") == read("native"), "G-code differs: {root:?}");
        }
    }
}

#[test]
fn valid_app_config_selects_the_preset_folder() {
    Case::new("valid", Some(VALID_CONF)).compare(true);
}

#[test]
fn trailing_checksum_and_garbage_keep_the_preset_folder() {
    Case::new(
        "checksum",
        Some(&format!(
            "{VALID_CONF}\n# MD5 checksum 0123456789ABCDEF0123456789ABCDEF\n"
        )),
    )
    .compare(true);
    Case::new("garbage", Some(&format!("{VALID_CONF}\ngarbage"))).compare(true);
}

#[test]
fn invalid_app_config_falls_back_to_the_default_folder() {
    Case::new(
        "presets-scalar",
        Some(r#"{"app": {"preset_folder": "chosen"}, "presets": {"machine": 5}}"#),
    )
    .compare(false);
    Case::new(
        "models-malformed",
        Some(r#"{"app": {"preset_folder": "chosen"}, "models": [{"vendor": "Creality"}]}"#),
    )
    .compare(false);
    Case::new("broken-json", Some("{ invalid json")).compare(false);
}

impl Case {
    pub(super) fn compare_export(&self, success: bool) {
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            return;
        };
        let argv: Vec<OsString> = [
            "--datadir".into(),
            self.data.clone().into_os_string(),
            "--load-settings".into(),
            self.child.clone().into_os_string(),
            "--export-settings".into(),
            "out/settings.json".into(),
            repo_root().join(SAVED).into_os_string(),
        ]
        .to_vec();
        let root = &self.root;
        let native = run(runner.bin(), root, "native", &argv);
        assert_eq!(
            native.status.code(),
            Some(if success { 0 } else { 251 }),
            "{root:?}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        let ares = run(&stage_installed_cli(root), root, "ares", &argv);
        assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
        assert_eq!(ares.stdout, native.stdout, "{root:?}");
        assert_eq!(ares.stderr, native.stderr, "{root:?}");
        let native_cwd = root.join("native/cwd");
        let ares_cwd = root.join("ares/cwd");
        let names = |cwd: &std::path::Path| {
            let mut names = inventory(cwd);
            names.retain(|name| name != "00000.log");
            names
        };
        assert_eq!(names(&ares_cwd), names(&native_cwd), "{root:?}");
        let native_report = fs::read(native_cwd.join("result.json")).unwrap_or_default();
        let ares_report = fs::read(ares_cwd.join("result.json")).unwrap_or_default();
        assert!(
            result_comparison_bytes(&ares_report) == result_comparison_bytes(&native_report),
            "result.json differs: {root:?}"
        );
        if success {
            let native_bytes = fs::read(native_cwd.join("out/settings.json")).unwrap_or_default();
            let ares_bytes = fs::read(ares_cwd.join("out/settings.json")).unwrap_or_default();
            assert_eq!(ares_bytes, native_bytes, "settings.json differs: {root:?}");
        }
    }
}
