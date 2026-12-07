use super::{SNAPSHOT, compare_project, compare_with_native_check, rewrite_project, smooth};

const ENDER: &[u8] = include_bytes!(
    "../../../../../tests/parity/klipper-separate-jerk-precision/exact-milli-control.3mf"
);
const PREFIX: &str = "; total layer number: ";
const TAG: &str = ";_GP_TOTAL_LAYER_NUMBER_PLACEHOLDER";
const NEAR_TAG: &str = ";_GP_TOTAL_LAYER_NUMBER_PLACEHOLDER suffix";
const LITERAL: &str = "; total layer number: 999";
const BEGIN: &str = "; AUTHORED_LAYER_COUNT_BEGIN\n";
const END: &str = "; AUTHORED_LAYER_COUNT_END\n";
const SNAPSHOT_END: &str = "; SKIPPABLE_END";

#[test]
fn bbl_stock_header() {
    snapshot("total-layer-bbl-stock-", None);
}

#[test]
fn bbl_expands_exact_tag_in_snapshot() {
    snapshot("total-layer-bbl-exact-", Some(TAG));
}

#[test]
fn bbl_preserves_tag_with_suffix() {
    snapshot("total-layer-bbl-near-", Some(NEAR_TAG));
}

#[test]
fn bbl_preserves_literal_count_in_snapshot() {
    snapshot("total-layer-bbl-literal-", Some(LITERAL));
}

#[test]
fn bbl_preserves_literal_count_before_header() {
    let project = edit_template(&smooth(SNAPSHOT), "file_start_gcode", |old| {
        let probe = format!("{BEGIN}{LITERAL}\n{END}");
        if old.is_empty() {
            probe
        } else {
            format!("{}\n{probe}", old.trim_end_matches('\n'))
        }
    });
    compare_with_native_check(&project, "total-layer-bbl-file-start-", true, |native| {
        check_header(native, "; CHANGE_LAYER", 33);
        let (before_header, _) = native.split_once("; HEADER_BLOCK_START\n").unwrap();
        let (_, authored, _) = authored_span(before_header);
        assert_eq!(authored.strip_suffix('\n'), Some(LITERAL));
    });
}

#[test]
fn compatible_stock_header() {
    compatible("total-layer-compatible-stock-", None);
}

#[test]
fn compatible_expands_exact_tag_in_machine_end() {
    compatible("total-layer-compatible-exact-", Some(TAG));
}

#[test]
fn compatible_preserves_tag_with_suffix() {
    compatible("total-layer-compatible-near-", Some(NEAR_TAG));
}

#[test]
fn compatible_preserves_literal_count_in_machine_end() {
    compatible("total-layer-compatible-literal-", Some(LITERAL));
}

fn snapshot(label: &str, comment: Option<&str>) {
    let stock = smooth(SNAPSHOT);
    let project = comment.map(|line| {
        edit_template(&stock, "time_lapse_gcode", |template| {
            assert_eq!(template.matches(SNAPSHOT_END).count(), 1);
            let probe =
                format!("{{if layer_num == 1}}\n{BEGIN}{line}\n{END}{{endif}}\n{SNAPSHOT_END}");
            template.replace(SNAPSHOT_END, &probe)
        })
    });
    compare_with_native_check(
        project.as_deref().unwrap_or(&stock),
        label,
        true,
        |native| {
            let count = check_header(native, "; CHANGE_LAYER", 33);
            if let Some(comment) = comment {
                let (before, authored, after) = authored_span(native);
                let (_, snapshot) = before.rsplit_once("; SKIPPABLE_START\n").unwrap();
                assert!(
                    snapshot
                        .lines()
                        .any(|line| line.trim_start().starts_with("M9711 "))
                );
                assert!(!snapshot.lines().any(|line| line == SNAPSHOT_END));
                assert_eq!(
                    after.lines().find(|line| !line.is_empty()),
                    Some(SNAPSHOT_END)
                );
                assert_eq!(
                    authored.strip_suffix('\n'),
                    Some(if comment == TAG { count } else { comment })
                );
            }
        },
    );
}

fn compatible(label: &str, comment: Option<&str>) {
    let project = comment.map(|line| {
        edit_template(ENDER, "machine_end_gcode", |template| {
            format!("{}\n{BEGIN}{line}\n{END}", template.trim_end_matches('\n'))
        })
    });
    compare_project(project.as_deref().unwrap_or(ENDER), label, |native| {
        let count = check_header(native, ";LAYER_CHANGE", 50);
        if let Some(comment) = comment {
            let (_, body) = native.split_once("; HEADER_BLOCK_END\n").unwrap();
            let (executable, _) = body.split_once("; EXECUTABLE_BLOCK_END\n").unwrap();
            let (before, authored, _) = authored_span(executable);
            assert_eq!(
                before
                    .lines()
                    .filter(|&line| line == ";LAYER_CHANGE")
                    .count(),
                50
            );
            assert_eq!(
                authored.strip_suffix('\n'),
                Some(if comment == TAG { count } else { comment })
            );
        }
    });
}

fn edit_template(project: &[u8], key: &str, edit: impl Fn(&str) -> String) -> Vec<u8> {
    rewrite_project(project, |name, content| {
        if name != "Metadata/project_settings.config" {
            return content.to_owned();
        }
        let mut settings: serde_json::Value = serde_json::from_str(content).unwrap();
        settings[key] = edit(settings[key].as_str().unwrap_or("")).into();
        serde_json::to_string(&settings).unwrap()
    })
}

fn check_header<'a>(native: &'a str, layer_tag: &str, expected: usize) -> &'a str {
    assert_eq!(
        native.lines().filter(|&line| line == layer_tag).count(),
        expected
    );
    let (_, header) = native.split_once("; HEADER_BLOCK_START\n").unwrap();
    let (header, _) = header.split_once("; HEADER_BLOCK_END\n").unwrap();
    let mut counts = header.lines().filter(|line| line.starts_with(PREFIX));
    let line = counts.next().unwrap();
    assert_eq!(
        line.strip_prefix(PREFIX).unwrap().parse::<usize>().unwrap(),
        expected
    );
    assert_eq!(counts.next(), None);
    line
}

fn authored_span(stream: &str) -> (&str, &str, &str) {
    assert_eq!(stream.matches(BEGIN).count(), 1);
    assert_eq!(stream.matches(END).count(), 1);
    let (before, rest) = stream.split_once(BEGIN).unwrap();
    let (authored, after) = rest.split_once(END).unwrap();
    (before, authored, after)
}
