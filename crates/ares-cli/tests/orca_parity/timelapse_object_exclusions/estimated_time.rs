use super::{SNAPSHOT, compare_project, compare_with_native_check, rewrite_project, smooth};

const ENDER: &[u8] = include_bytes!(
    "../../../../../tests/parity/klipper-separate-jerk-precision/exact-milli-control.3mf"
);
const BEGIN: &str = "; AUTHORED_TIME_BEGIN\n";
const END: &str = "; AUTHORED_TIME_END\n";
const SNAPSHOT_END: &str = "; SKIPPABLE_END";
const TAG: &str = ";_GP_ESTIMATED_PRINTING_TIME_PLACEHOLDER";
const MODEL: &str = "; model printing time:";
const OVERALL: &str = "; estimated printing time (normal mode) = ";
const PREPARATION: &str = "; estimated first layer printing time (normal mode) = ";
const ZERO: &str = "; estimated printing time (normal mode) = 0s";
const FIRST_LAYER: &str = "; estimated first layer printing time (normal mode) = 7s";

#[test]
fn bbl_stock_header() {
    bbl("estimate-bbl-stock-", None);
}

#[test]
fn bbl_preserves_nonzero_normal_time() {
    bbl(
        "estimate-bbl-normal-nonzero-",
        Some("; estimated printing time (normal mode) = 1s"),
    );
}

#[test]
fn bbl_preserves_model_and_total_time() {
    bbl(
        "estimate-bbl-model-",
        Some("; model printing time: 12s; total estimated time: 34s"),
    );
}

#[test]
fn bbl_preserves_first_layer_time() {
    bbl("estimate-bbl-first-layer-", Some(FIRST_LAYER));
}

#[test]
fn bbl_preserves_zero_normal_time() {
    bbl("estimate-bbl-zero-", Some(ZERO));
}

#[test]
fn bbl_expands_reserved_tag() {
    bbl("estimate-bbl-tag-", Some(TAG));
}

#[test]
fn compatible_stock_footer() {
    compatible("estimate-compatible-stock-", None);
}

#[test]
fn compatible_preserves_zero_normal_time() {
    compatible("estimate-compatible-zero-", Some(ZERO));
}

#[test]
fn compatible_preserves_first_layer_time() {
    compatible("estimate-compatible-first-layer-", Some(FIRST_LAYER));
}

#[test]
fn compatible_expands_reserved_tag() {
    compatible("estimate-compatible-tag-", Some(TAG));
}

fn bbl(label: &str, comment: Option<&str>) {
    let mut project = smooth(SNAPSHOT);
    if let Some(comment) = comment {
        project = insert(&project, "time_lapse_gcode", |template| {
            assert_eq!(template.matches(SNAPSHOT_END).count(), 1);
            let probe =
                format!("{{if layer_num == 1}}\n{BEGIN}{comment}\n{END}{{endif}}\n{SNAPSHOT_END}");
            template.replace(SNAPSHOT_END, &probe)
        });
    }
    compare_with_native_check(&project, label, true, |native| {
        let (_, header) = native.split_once("; HEADER_BLOCK_START\n").unwrap();
        let (header, _) = header.split_once("; HEADER_BLOCK_END\n").unwrap();
        let estimates = estimates(header, MODEL);
        if let Some(comment) = comment {
            let (before, after) = native.split_once(BEGIN).unwrap();
            let (_, snapshot) = before.rsplit_once("; SKIPPABLE_START\n").unwrap();
            assert!(
                snapshot
                    .lines()
                    .any(|line| line.trim_start().starts_with("M9711 "))
            );
            assert_eq!(
                after
                    .split_once(END)
                    .unwrap()
                    .1
                    .lines()
                    .find(|line| !line.is_empty()),
                Some(SNAPSHOT_END)
            );
            check_authored(native, comment, &estimates);
        }
    });
}

fn compatible(label: &str, comment: Option<&str>) {
    let project = comment.map(|comment| {
        insert(ENDER, "machine_end_gcode", |template| {
            format!(
                "{}\n{BEGIN}{comment}\n{END}",
                template.trim_end_matches('\n')
            )
        })
    });
    compare_project(project.as_deref().unwrap_or(ENDER), label, |native| {
        let (executable, footer) = native.split_once("; EXECUTABLE_BLOCK_END\n").unwrap();
        let estimates = estimates(footer, OVERALL);
        if let Some(comment) = comment {
            check_authored(executable, comment, &estimates);
        }
    });
}

fn insert(project: &[u8], key: &str, patch: impl Fn(&str) -> String) -> Vec<u8> {
    rewrite_project(project, |name, content| {
        if name != "Metadata/project_settings.config" {
            return content.to_owned();
        }
        let mut settings: serde_json::Value = serde_json::from_str(content).unwrap();
        settings[key] = patch(settings[key].as_str().unwrap()).into();
        serde_json::to_string(&settings).unwrap()
    })
}

fn estimates<'a>(section: &'a str, overall: &str) -> [&'a str; 2] {
    let mut lines = section
        .lines()
        .filter(|line| line.starts_with(overall) || line.starts_with(PREPARATION));
    let total = lines.next().unwrap();
    let first_layer = lines.next().unwrap();
    assert!(total.starts_with(overall));
    assert!(first_layer.starts_with(PREPARATION));
    assert_eq!(lines.next(), None);
    [total, first_layer]
}

fn check_authored(native: &str, comment: &str, estimates: &[&str; 2]) {
    assert_eq!(native.matches(BEGIN).count(), 1);
    assert_eq!(native.matches(END).count(), 1);
    let (_, after) = native.split_once(BEGIN).unwrap();
    let (authored, _) = after.split_once(END).unwrap();
    let expected: &[&str] = if comment == TAG {
        estimates
    } else {
        &[comment]
    };
    assert!(
        authored.lines().eq(expected.iter().copied()),
        "{authored:?}"
    );
}
