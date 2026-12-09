use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, profile_entry::plater_archive::rewrite_archive},
};

const PROJECT: &[u8] = include_bytes!("../../../../../tests/parity/validation/semm-m104-k3m.3mf");
const PREFIX: &str = "; MANUAL_TOOL_CHANGE T";
const FIRST: &str = "; change layer=-1 count=1 from=-1 to=0";
const NEXT: &str = "; change layer=1 count=2 from=0 to=1";
const AUTHORED: &str = "; MANUAL_TOOL_CHANGE T1 ; authored comment";
const EXPECTED_USAGE: &str = "; filament used [mm] = 238.38, 271.52";

fn project(manual: bool, authored: bool) -> Vec<u8> {
    rewrite_archive(PROJECT, |name, source| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(source).unwrap();
        settings["manual_filament_change"] = json!(if manual { "1" } else { "0" });
        let change = settings["change_filament_gcode"].as_str().unwrap();
        settings["change_filament_gcode"] = json!(format!(
            "{change}\n; change layer=[layer_num] count=[toolchange_count] from=[previous_extruder] to=[next_extruder]\n"
        ));
        if authored {
            let start = settings["filament_start_gcode"][0].as_str().unwrap();
            settings["filament_start_gcode"][0] = json!(format!("{start}\n{AUTHORED}"));
        }
        Some(settings.to_string())
    })
}

fn check(label: &str, manual: bool, authored: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, &project(manual, authored), label);
    let native = &case.native;
    let tags: Vec<_> = native
        .lines()
        .filter(|line| line.starts_with(PREFIX))
        .collect();
    assert_eq!(native.lines().any(|line| line == FIRST), !manual);
    assert!(native.lines().any(|line| line == NEXT));
    assert!(native.lines().any(|line| line == EXPECTED_USAGE));
    if manual {
        assert_eq!(tags.len(), 75);
        assert!(tags[0].starts_with("; MANUAL_TOOL_CHANGE T0"));
        assert!(tags[1].starts_with("; MANUAL_TOOL_CHANGE T1"));
        assert!(native.find(tags[0]).unwrap() < native.find(NEXT).unwrap());
    } else if authored {
        assert!(!tags.is_empty());
        assert!(tags.iter().all(|line| *line == AUTHORED));
        assert!(native.find("\nT0 ; change extruder\n").unwrap() < native.find(AUTHORED).unwrap());
    } else {
        assert!(tags.is_empty());
    }
    case.compare(GenerationMetadata::default());
}

#[test]
fn generated_manual_tags_select_filaments_for_accounting() {
    check("manual-selection-", true, false);
}

#[test]
fn executable_selection_still_accounts_when_manual_mode_is_off() {
    check("executable-selection-", false, false);
}

#[test]
fn authored_manual_tag_is_inert_when_manual_mode_is_off() {
    check("inert-manual-tag-", false, true);
}
