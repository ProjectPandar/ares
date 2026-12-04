//! Filament change ticks set on the browser's layer slider against Native on the project the
//! browser saved (`Plater.cpp:8195-8215`). Native slices the saved bytes with `--slice 0`, and
//! re-saves them with `--export-3mf`, whose `Metadata/custom_gcode_per_layer.xml`
//! (`bbs_3mf.cpp:9079-9132`) must equal the browser's byte for byte. The capture and the saved
//! project come from web/e2e/layerTicks.spec.ts, which also compares Native's G-code against the
//! capture: the browser opts into thumbnail images the headless reference has none of, and taking
//! them out needs the browser page that validates them (ARD-0113), so this run leaves its
//! reference in the file `ARES_NATIVE_GCODE_OUT` names and the spec compares the bytes.

use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, stages},
};
use serde_json::{Map, Value};
use std::{fs, io::Read, path::Path};

const TICKS: &str = "Metadata/custom_gcode_per_layer.xml";
/// The file this run writes Native's G-code to, for the spec's byte comparison.
const REFERENCE: &str = "ARES_NATIVE_GCODE_OUT";
/// The groups the Native CLI prints for a config without them (`OrcaSlicer.cpp:3202-3205`), while
/// the plater stores a group only when some entry is non-empty (`PresetBundle.cpp:5776-5838`).
const GROUPS: [&str; 4] = [
    "compatible_machine_expression_group",
    "compatible_process_expression_group",
    "inherits_group",
    "different_settings_to_system",
];

fn entry(project: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(project)).unwrap();
    let mut file = archive.by_name(name).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).unwrap();
    Some(bytes)
}

/// `native` without the group lines the saved config lacks; every entry of a removed line is empty.
fn without_cli_groups(native: &str, project: &[u8]) -> String {
    let config: Map<String, Value> =
        serde_json::from_slice(&entry(project, "Metadata/project_settings.config").unwrap())
            .unwrap();
    native
        .split_inclusive('\n')
        .filter(|line| {
            let Some(group) = GROUPS
                .iter()
                .find(|group| line.starts_with(&format!("; {group} = ")))
            else {
                return true;
            };
            if config.contains_key(*group) {
                return true;
            }
            let entries = line[format!("; {group} = ").len()..].trim_end_matches('\n');
            assert!(
                entries
                    .split(';')
                    .all(|entry| entry.is_empty() || entry == "\"\""),
                "every Native {group} entry is empty: {line:?}"
            );
            false
        })
        .collect()
}

/// Native's `--export-3mf` of the saved project, in `root`.
fn native_resave(runner: &OrcaRunner, root: &Path) -> Vec<u8> {
    let output = root.join("native.resaved.3mf");
    stages::run(
        runner.bin(),
        [
            "--debug".to_owned(),
            "0".to_owned(),
            "--export-3mf".to_owned(),
            output.to_str().unwrap().to_owned(),
            root.join("input.3mf").to_str().unwrap().to_owned(),
        ],
        stages::Stage::Export,
        root,
    )
    .unwrap_or_else(|error| panic!("Native --export-3mf: {error}; artifacts {root:?}"));
    fs::read(output).unwrap()
}

#[test]
fn browser_layer_ticks_match_native_on_the_saved_project() {
    let (Some(capture), Some(saved)) = (
        std::env::var_os("ARES_BROWSER_GCODE"),
        std::env::var_os("ARES_BROWSER_PROJECT"),
    ) else {
        crate::native_environment::skipped(
            "browser capture absent; run via web/e2e/layerTicks.spec.ts",
        );
        return;
    };
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let out = std::env::var_os(REFERENCE)
        .unwrap_or_else(|| panic!("{REFERENCE} names the file the spec compares the capture with"));
    let project = fs::read(saved).unwrap();
    let case = NativeCase::slice(&runner, &project, "web-layer-ticks-");
    let reference = without_cli_groups(&case.native, &project);
    fs::write(case.root.join("native.plater.gcode"), &reference).unwrap();
    fs::write(out, &reference).unwrap();
    fs::write(case.root.join("browser.gcode"), fs::read(capture).unwrap()).unwrap();
    let ticks = entry(&project, TICKS).expect("the saved project holds the plate's ticks");
    let resaved = entry(&native_resave(&runner, &case.root), TICKS)
        .expect("Native re-saves the plate's ticks");
    fs::write(case.root.join("browser.ticks.xml"), &ticks).unwrap();
    fs::write(case.root.join("native.ticks.xml"), &resaved).unwrap();
    assert!(
        resaved == ticks,
        "{TICKS} differs from Native's re-save; artifacts {:?}",
        case.root
    );
}
