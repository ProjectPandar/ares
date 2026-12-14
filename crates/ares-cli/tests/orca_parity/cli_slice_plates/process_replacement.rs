use std::{ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use super::{
    super::{
        cli_no_check::run, export_3mf_sliced::write_saved_input,
        export_3mf_sliced_rejection::rewrite_project,
    },
    compare, outputs,
};
use crate::runner::OrcaRunner;

const UNKNOWN: &str = "Unresolved filament @P1-X1";
const EXPRESSION: &str = "compatible_process_expression_group";
const FLOW: &str = "pellet_flow_coefficient";

#[test]
fn selected_plate_resolves_the_saved_filament_with_a_new_process() {
    verify("1", false, |_| {});
}

#[test]
fn all_plates_resolve_the_saved_filament_with_a_new_process() {
    verify("0", false, |_| {});
}

#[test]
fn unknown_filament_keeps_the_saved_settings() {
    verify("1", false, |config| {
        config["filament_settings_id"] = json!([UNKNOWN]);
    });
}

#[test]
fn custom_filament_resolves_its_saved_system_parent() {
    verify("1", false, |config| {
        config["inherits_group"][1] = config["filament_settings_id"][0].clone();
        config["filament_settings_id"] = json!([UNKNOWN]);
    });
}

#[test]
fn filament_condition_replaces_the_saved_process_expression() {
    verify("1", false, |config| config[EXPRESSION] = json!(["PLA"]));
}

#[test]
fn retained_filament_keeps_the_saved_flow_coefficient() {
    verify("1", false, |config| config[FLOW] = json!(["0.73"]));
}

#[test]
fn loading_the_same_printer_skips_filament_resolution() {
    verify("1", true, |_| {});
}

fn verify(plate: &str, load_machine: bool, edit: impl Fn(&mut Value)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("source/cwd");
    fs::create_dir_all(source.join("out")).unwrap();
    write_saved_input(&runner, &source);
    let project = root.join("project.3mf");
    let input = rewrite_project(
        &fs::read(source.join("saved.3mf")).unwrap(),
        |name, text| {
            if name != "Metadata/project_settings.config" {
                return text.to_owned();
            }
            let mut config: Value = serde_json::from_str(text).unwrap();
            assert_eq!(config["filament_settings_id"], json!(["AliZ PLA @P1-X1"]));
            assert_eq!(config["inherits_group"], json!(["", "", ""]));
            assert_eq!(config["different_settings_to_system"], json!(["", "", ""]));
            assert!(config.get(EXPRESSION).is_none() && config.get(FLOW).is_none());
            edit(&mut config);
            serde_json::to_string(&config).unwrap()
        },
    );
    fs::write(&project, input).unwrap();
    let mut settings = source.join("process.json").display().to_string();
    if load_machine {
        settings = format!("{};{settings}", source.join("machine.json").display());
    }
    let argv = [
        "--debug",
        "0",
        "--load-settings",
        &settings,
        "--slice",
        plate,
        "--outputdir",
        "out",
        project.to_str().unwrap(),
    ]
    .map(OsString::from);
    let native = run(runner.bin(), root, "native", &argv);
    assert!(native.status.success(), "{native:?} {root:?}");
    let expected = outputs(&root.join("native/cwd"), true, &["plate_1.gcode"]);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let actual = outputs(&root.join("ares/cwd"), true, &["plate_1.gcode"]);
    compare(&expected, &actual, false, root);
}
