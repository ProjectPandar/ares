//! A plate's filament grouping set in the browser against Native `--slice 0` on the
//! project the browser saved (`Plater::open_filament_map_setting_dialog`,
//! `Plater.cpp:23269-23330`). The capture and the saved project come from
//! web/e2e/plateFilamentGrouping.spec.ts or web/e2e/sidebarFilamentGrouping.spec.ts.

use crate::{OrcaRunner, golden, runner::native_api_cli::NativeCase};
use serde_json::{Map, Value};
use std::{fs, io::Read};

/// The lists the plater composes from its presets and stores only when some entry is
/// non-empty (`PresetBundle.cpp:6126-6144`), while the Native CLI creates them for a config
/// without them (`OrcaSlicer.cpp:3240-3241, 3405`), as web/e2e/platerExport.ts `withoutCliGroups`.
const GROUPS: [&str; 5] = [
    "compatible_machine_expression_group",
    "compatible_process_expression_group",
    "inherits_group",
    "different_settings_to_system",
    "print_compatible_printers",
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

/// `native` as the plater prints `config`: without the group lines the saved config lacks, every entry of a removed
/// line being empty, and with the AMS counts it holds, which the CLI replaces for the automatic maps of several
/// nozzles (`OrcaSlicer.cpp:7001-7026`).
pub(super) fn without_cli_groups(native: &str, config: &Map<String, Value>) -> String {
    let ams_counts = config.get("extruder_ams_count").map(|counts| {
        let counts: Vec<&str> = counts
            .as_array()
            .unwrap()
            .iter()
            .map(|count| count.as_str().unwrap())
            .collect();
        format!("; extruder_ams_count = {}\n", counts.join(";"))
    });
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
        .map(|line| match &ams_counts {
            Some(counts) if line.starts_with("; extruder_ams_count = ") => counts,
            _ => line,
        })
        .collect()
}

/// `reference` with the plater's config lines where the CLI cannot show them: the
/// `[CLI line, plater line]` pairs of web/e2e/platerOracle.ts `savedGuiConfigLines`, from the
/// preset-select probe's load of the saved project (`Preset.cpp:1106-1113`). A replaced line must
/// be the CLI's own.
pub(super) fn with_gui_config(reference: &str) -> String {
    let path = std::env::var_os("ARES_GUI_CONFIG_LINES")
        .expect("ARES_GUI_CONFIG_LINES: the plater's config lines of the saved project");
    let pairs: Vec<(String, String)> = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let (head, rest) = reference.split_once("; CONFIG_BLOCK_START\n").unwrap();
    let (block, tail) = rest.split_once("; CONFIG_BLOCK_END\n").unwrap();
    let mut lines: Vec<&str> = block.lines().collect();
    for (cli, gui) in &pairs {
        let key = &cli[..cli.find(" = ").unwrap() + 3];
        let Some(line) = lines.iter_mut().find(|line| line.starts_with(key)) else {
            continue;
        };
        assert_eq!(*line, cli, "the CLI prints its reloaded value");
        *line = gui;
    }
    format!(
        "{head}; CONFIG_BLOCK_START\n{}\n; CONFIG_BLOCK_END\n{tail}",
        lines.join("\n")
    )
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
    let reference = with_gui_config(&without_cli_groups(&case.native, &project_config(&project)));
    fs::write(case.root.join("native.plater.gcode"), &reference).unwrap();
    let browser = fs::read(capture).unwrap();
    fs::write(case.root.join("browser.gcode"), &browser).unwrap();
    golden::compare_ordered_bytes_generator_only(reference.as_bytes(), &browser)
        .map_err(|error| format!("{error}; artifacts {:?}", case.root))
        .unwrap();
}
