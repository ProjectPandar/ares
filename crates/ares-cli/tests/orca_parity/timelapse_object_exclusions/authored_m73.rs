use super::{SNAPSHOT, compare, compare_with_native_check, rewrite_project, smooth};

const SNAPSHOT_END: &str = "; SKIPPABLE_END";
const AUTHORED_BEGIN: &str = "; AUTHORED_PROGRESS_BEGIN\n";
const AUTHORED_END: &str = "; AUTHORED_PROGRESS_END\n";

#[test]
fn stock_snapshot_preserves_generated_progress() {
    compare(&smooth(SNAPSHOT), "m73-stock-", true);
}

#[test]
fn non_marker_command_with_progress() {
    compare_authored("M73 P0 R1", true, "m73-near-marker-on-");
}

#[test]
fn non_marker_command_without_progress() {
    compare_authored("M73 P0 R1", false, "m73-near-marker-off-");
}

#[test]
fn literal_start_command_with_progress() {
    compare_authored("M73 P0 R0", true, "m73-authored-start-on-");
}

#[test]
fn literal_start_command_without_progress() {
    compare_authored("M73 P0 R0", false, "m73-authored-start-off-");
}

#[test]
fn literal_end_command_with_progress() {
    compare_authored("M73 P100 R0", true, "m73-authored-end-on-");
}

#[test]
fn literal_end_command_without_progress() {
    compare_authored("M73 P100 R0", false, "m73-authored-end-off-");
}

fn compare_authored(command: &str, progress: bool, label: &str) {
    let project = rewrite_project(&smooth(SNAPSHOT), |name, content| {
        if name != "Metadata/project_settings.config" {
            return content.to_owned();
        }
        let mut settings: serde_json::Value = serde_json::from_str(content).unwrap();
        let template = settings["time_lapse_gcode"].as_str().unwrap();
        assert_eq!(template.matches(SNAPSHOT_END).count(), 1);
        let probe = format!(
            "{{if layer_num == 1}}\n{AUTHORED_BEGIN}{command}\n{AUTHORED_END}{{endif}}\n{SNAPSHOT_END}"
        );
        settings["time_lapse_gcode"] = template.replace(SNAPSHOT_END, &probe).into();
        settings["disable_m73"] = if progress { "0" } else { "1" }.into();
        serde_json::to_string(&settings).unwrap()
    });
    compare_with_native_check(&project, label, true, |native| {
        assert_eq!(native.matches(AUTHORED_BEGIN).count(), 1);
        let (before, after) = native.split_once(AUTHORED_BEGIN).unwrap();
        let (_, snapshot) = before.rsplit_once("; SKIPPABLE_START\n").unwrap();
        assert!(
            snapshot
                .lines()
                .any(|line| line.trim_start().starts_with("M9711 "))
        );
        let (authored, tail) = after.split_once(AUTHORED_END).unwrap();
        assert_eq!(authored.strip_suffix('\n'), Some(command));
        assert_eq!(
            tail.lines().find(|line| !line.is_empty()),
            Some(SNAPSHOT_END)
        );
        let progress_count = native
            .lines()
            .filter(|line| line.starts_with("M73 P"))
            .count();
        if progress {
            assert!(progress_count > 1);
        } else {
            assert_eq!(progress_count, 1);
        }
    });
}
