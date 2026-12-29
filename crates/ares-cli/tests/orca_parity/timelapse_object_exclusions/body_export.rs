use super::{compare_project, rewrite_project};

const ENDER: &[u8] = include_bytes!(
    "../../../../../tests/parity/klipper-separate-jerk-precision/exact-milli-control.3mf"
);
const STOP_PROJECT: &[u8] = include_bytes!("../../../../../tests/parity/orca_cli_ender3.3mf");
const STOP_OVERRIDES: &[u8] =
    include_bytes!("../../../../../tests/parity/color-change/m73-stop/stop-times/overrides.json");
const BEGIN: &str = "; AUTHORED_BODY_EXPORT_BEGIN\n";
const END: &str = "; AUTHORED_BODY_EXPORT_END\n";
const MESSAGE: &str = "M117 export control";
const TAGS: [&str; 4] = [
    ";_GP_FIRST_LINE_M73_PLACEHOLDER",
    ";_GP_LAST_LINE_M73_PLACEHOLDER",
    ";_GP_ESTIMATED_PRINTING_TIME_PLACEHOLDER",
    ";_GP_TOTAL_LAYER_NUMBER_PLACEHOLDER",
];

#[test]
fn compatible_emits_progress_for_a_short_move_before_the_first_marker() {
    let project = file_start_project(ENDER, 6000);
    compare_project(&project, "body-export-compatible-short-move-", |native| {
        assert_authored_progress(native, "G1 X20 F6000");
    });
}

#[test]
fn compatible_emits_progress_for_a_slow_move_before_the_first_marker() {
    let project = file_start_project(ENDER, 60);
    compare_project(&project, "body-export-compatible-slow-move-", |native| {
        assert_authored_progress(native, "G1 X20 F60");
    });
}

#[test]
fn compatible_keeps_the_fractional_stop_when_progress_is_disabled() {
    let project = with_stop_overrides();
    compare_project(&project, "body-export-disabled-stop-", |native| {
        assert!(native.lines().any(|line| line == ";PAUSE_PRINT"));
        // 2.5.5 GCodeWriter.cpp:780 returns before writing M73 when disable_m73=1.
        assert!(
            native.lines().all(|line| !line.starts_with("M73 ")),
            "{native}"
        );
    });
}

#[test]
fn compatible_preserves_crlf_reserved_tags_as_literal_lines() {
    let project = rewrite_project(ENDER, |name, content| {
        if name != "Metadata/project_settings.config" {
            return content.to_owned();
        }
        let mut settings: serde_json::Value = serde_json::from_str(content).unwrap();
        let authored = TAGS
            .into_iter()
            .chain([MESSAGE])
            .map(|line| format!("{line}\r\n"))
            .collect::<String>();
        let end = settings["machine_end_gcode"].as_str().unwrap();
        settings["machine_end_gcode"] =
            format!("{}\n{BEGIN}{authored}{END}", end.trim_end_matches('\n')).into();
        serde_json::to_string(&settings).unwrap()
    });
    compare_project(&project, "body-export-crlf-tags-", |native| {
        let (_, authored, _) = authored_span(native);
        for tag in TAGS {
            assert!(
                authored.contains(&format!("{tag}\r\n")),
                "Native did not preserve CRLF tag: {tag}"
            );
        }
        assert!(authored.contains(&format!("{MESSAGE}\r\n")));
    });
}

fn file_start_project(project: &[u8], feedrate: u32) -> Vec<u8> {
    rewrite_project(project, |name, content| {
        if name != "Metadata/project_settings.config" {
            return content.to_owned();
        }
        let mut settings: serde_json::Value = serde_json::from_str(content).unwrap();
        let end = settings["file_start_gcode"].as_str().unwrap_or_default();
        let authored =
            format!("{BEGIN}G90\nG1 X20 F{feedrate}\nG1 X0 F{feedrate}\n{MESSAGE}\n{END}");
        settings["file_start_gcode"] = if end.is_empty() {
            authored.into()
        } else {
            format!("{}\n{authored}", end.trim_end_matches('\n')).into()
        };
        serde_json::to_string(&settings).unwrap()
    })
}

fn with_stop_overrides() -> Vec<u8> {
    rewrite_project(STOP_PROJECT, |name, content| {
        if name != "Metadata/project_settings.config" {
            return content.to_owned();
        }
        let mut settings: serde_json::Value = serde_json::from_str(content).unwrap();
        let overrides: serde_json::Value = serde_json::from_slice(STOP_OVERRIDES).unwrap();
        for (key, value) in overrides.as_object().unwrap() {
            settings[key] = value.clone();
        }
        settings["disable_m73"] = "1".into();
        serde_json::to_string(&settings).unwrap()
    })
}

fn assert_authored_progress(native: &str, move_line: &str) {
    let (before, authored, after) = authored_span(native);
    assert!(!before.contains("; HEADER_BLOCK_START\n"));
    assert!(after.contains("; HEADER_BLOCK_START\n"));
    assert!(authored.contains(move_line));
    assert!(authored.lines().any(|line| line.starts_with("M73 P")));
    assert!(authored.contains(MESSAGE));
}

fn authored_span(stream: &str) -> (&str, &str, &str) {
    assert_eq!(stream.matches(BEGIN).count(), 1);
    assert_eq!(stream.matches(END).count(), 1);
    let (before, rest) = stream.split_once(BEGIN).unwrap();
    let (authored, after) = rest.split_once(END).unwrap();
    (before, authored, after)
}
