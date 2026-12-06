//! A plate's filament grouping set in the browser against Native `--slice 0` on the
//! project the browser saved (`Plater::open_filament_map_setting_dialog`,
//! `Plater.cpp:23269-23330`). The capture and the saved project come from
//! web/e2e/plateFilamentGrouping.spec.ts or web/e2e/sidebarFilamentGrouping.spec.ts.

use crate::{OrcaRunner, golden, runner::native_api_cli::NativeCase};
use serde_json::{Map, Value};
use std::{fs, io::Read};

/// The groups the plater composes from its presets and stores only when some entry is
/// non-empty (`PresetBundle.cpp:5776-5838`), while the Native CLI prints them for a config
/// without them (`OrcaSlicer.cpp:3202-3205`), as web/e2e/platerExport.ts `withoutCliGroups`.
const GROUPS: [&str; 4] = [
    "compatible_machine_expression_group",
    "compatible_process_expression_group",
    "inherits_group",
    "different_settings_to_system",
];

pub(super) fn project_config(project: &[u8]) -> Map<String, Value> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(project)).unwrap();
    let mut text = String::new();
    archive
        .by_name("Metadata/project_settings.config")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

/// `native` without the group lines the saved config lacks; every entry of a removed line is empty.
pub(super) fn without_cli_groups(native: &str, config: &Map<String, Value>) -> String {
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

#[test]
fn browser_plate_grouping_matches_native_on_the_saved_project() {
    let (Some(capture), Some(saved)) = (
        std::env::var_os("ARES_BROWSER_GCODE"),
        std::env::var_os("ARES_BROWSER_PROJECT"),
    ) else {
        crate::native_environment::skipped(
            "browser capture absent; run via web/e2e/plateFilamentGrouping.spec.ts",
        );
        return;
    };
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = fs::read(saved).unwrap();
    let case = NativeCase::slice(&runner, &project, "web-plate-grouping-");
    let reference = without_cli_groups(&case.native, &project_config(&project));
    fs::write(case.root.join("native.plater.gcode"), &reference).unwrap();
    let browser = fs::read(capture).unwrap();
    fs::write(case.root.join("browser.gcode"), &browser).unwrap();
    golden::compare_ordered_bytes_generator_only(reference.as_bytes(), &browser)
        .map_err(|error| format!("{error}; artifacts {:?}", case.root))
        .unwrap();
}
