//! `OrcaSlicer.cpp:2192-2202,2260,2345`, `PrintConfig.cpp:10348-10396`:
//! `different_settings_to_system` reflects `DynamicPrintConfig::normalize_fdm()`
//! mutations (`resolution` floor and `spiral_mode` overrides) against the
//! un-normalized parent preset in `PresetBundle`.

use std::{ffi::OsString, fs, path::PathBuf};

use serde_json::{Value, json};

use crate::{
    OrcaRunner, artifacts,
    case_support::{
        cli_compatible_expression_group::stage_installed_cli,
        cli_no_check::{gcode, inventory, run},
    },
    native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

const STL: &str = "tests/parity/cube10.stl";

fn join_list(paths: &[PathBuf]) -> OsString {
    let mut joined = OsString::new();
    for (index, path) in paths.iter().enumerate() {
        if index > 0 {
            joined.push(";");
        }
        joined.push(path);
    }
    joined
}

struct NormalizedDiffCase {
    root: PathBuf,
    data: PathBuf,
}

impl NormalizedDiffCase {
    fn new(label: &str, vendors: &[&str]) -> Self {
        let root = tempfile::Builder::new()
            .prefix(&format!("diff-settings-normalize-fdm-{label}-"))
            .tempdir_in(artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let data = root.join("data");
        let system = data.join("system");
        fs::create_dir_all(&system).unwrap();
        let profiles = repo_root().join("OrcaSlicer/resources/profiles");
        for vendor in vendors {
            for name in [(*vendor).to_owned(), format!("{vendor}.json")] {
                std::os::unix::fs::symlink(profiles.join(&name), system.join(&name)).unwrap();
            }
        }
        Self { root, data }
    }

    fn write_user(&self, rel: &str, mut value: Value) -> PathBuf {
        let file = self.data.join("user/default").join(rel);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        value["from"] = "User".into();
        value["instantiation"] = "true".into();
        value["version"] = "2.5.0.0".into();
        value["name"] = file.file_stem().unwrap().to_str().unwrap().into();
        fs::write(&file, value.to_string()).unwrap();
        file
    }

    fn compare(&self, settings: &[PathBuf], filaments: &[PathBuf], expected_diff_line: &str) {
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            return;
        };
        let argv: Vec<OsString> = vec![
            "--datadir".into(),
            self.data.clone().into(),
            "--load-settings".into(),
            join_list(settings),
            "--load-filaments".into(),
            join_list(filaments),
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            "out".into(),
            repo_root().join(STL).into(),
        ];
        let root = &self.root;
        let native = run(runner.bin(), root, "native", &argv);
        assert_eq!(
            native.status.code(),
            Some(0),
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
        let native_gcode = gcode(&root.join("native/cwd"));
        let ares_gcode = gcode(&root.join("ares/cwd"));
        let native_text = String::from_utf8_lossy(&native_gcode);
        assert!(
            native_text.lines().any(|line| line == expected_diff_line),
            "{root:?}: expected `{expected_diff_line}` in native G-code"
        );
        assert!(ares_gcode == native_gcode, "G-code differs: {root:?}");
    }
}

#[test]
fn prusa_mk4s_user_process_reports_clamped_resolution_in_different_settings() {
    let case = NormalizedDiffCase::new("prusa-res0", &["Prusa", "OrcaFilamentLibrary"]);
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("Prusa/machine/Prusa MK4S 0.4 nozzle.json");
    let filament = profiles.join("Prusa/filament/Generic PLA @Prusa MK4S.json");
    let process = case.write_user(
        "process/UserPrusaMK4S.json",
        json!({
            "type": "process",
            "inherits": "0.20mm SPEED @MK4S 0.4",
            "wall_loops": "3",
            "compatible_printers": ["Prusa MK4S 0.4 nozzle"]
        }),
    );
    case.compare(
        &[machine, process],
        &[filament],
        "; different_settings_to_system = \"resolution;wall_loops\";;",
    );
}

#[test]
fn spiral_mode_user_process_reports_normalized_fields_in_different_settings() {
    let case = NormalizedDiffCase::new("x1c-spiral", &["BBL", "OrcaFilamentLibrary"]);
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let filament = profiles.join("BBL/filament/Bambu PLA Basic @BBL X1C.json");
    let process = case.write_user(
        "process/UserX1CSpiral.json",
        json!({
            "type": "process",
            "inherits": "0.20mm Standard @BBL X1C",
            "spiral_mode": "1",
            "compatible_printers": ["Bambu Lab X1 Carbon 0.4 nozzle"]
        }),
    );
    case.compare(
        &[machine, process],
        &[filament],
        "; different_settings_to_system = \"sparse_infill_density;spiral_mode;top_shell_layers;wall_loops\";;",
    );
}
