use std::fmt::Write;

use super::{SNAPSHOT, compare_project, compare_with_native_check, rewrite_project, smooth};

const ENDER: &[u8] = include_bytes!(
    "../../../../../tests/parity/klipper-separate-jerk-precision/exact-milli-control.3mf"
);
const MASKS: [&str; 6] = [
    "; filament used [mm] =",
    "; filament used [g] =",
    "; total filament used [g] =",
    "; filament used [cm3] =",
    "; filament cost =",
    "; total filament cost =",
];
const TOKEN: &str = "@USED_FILAMENT_LENGTH@";
const NEAR_TOKEN: &str = "@USED_FILAMENT_LENGTH_SUFFIX@";
const NEAR_MASK: &str = ";  filament used [mm] = authored";
const BEGIN: &str = "; AUTHORED_MATERIAL_MASKS_BEGIN\n";
const END: &str = "; AUTHORED_MATERIAL_MASKS_END\n";
const SNAPSHOT_END: &str = "; SKIPPABLE_END";

#[test]
fn bbl_stock_statistics_match() {
    snapshot("mask-bbl-stock-", None);
}

#[test]
fn bbl_rewrites_lf_masks_in_snapshot() {
    snapshot("mask-bbl-lf-", Some("\n"));
}

#[test]
fn bbl_rewrites_crlf_masks_with_lf_in_snapshot() {
    snapshot("mask-bbl-crlf-", Some("\r\n"));
}

#[test]
fn compatible_stock_statistics_match() {
    compatible("mask-compatible-stock-", None);
}

#[test]
fn compatible_rewrites_lf_masks_in_machine_end() {
    compatible("mask-compatible-lf-", Some("\n"));
}

#[test]
fn compatible_rewrites_crlf_masks_with_lf_in_machine_end() {
    compatible("mask-compatible-crlf-", Some("\r\n"));
}

fn snapshot(label: &str, ending: Option<&str>) {
    let stock = smooth(SNAPSHOT);
    let project = ending.map(|ending| {
        let probe = probe(ending);
        edit_template(&stock, "time_lapse_gcode", |template| {
            assert_eq!(template.matches(SNAPSHOT_END).count(), 1);
            template.replace(
                SNAPSHOT_END,
                &format!("{{if layer_num == 1}}\n{probe}{{endif}}\n{SNAPSHOT_END}"),
            )
        })
    });
    compare_with_native_check(
        project.as_deref().unwrap_or(&stock),
        label,
        true,
        |native| {
            let Some(ending) = ending else {
                assert!(!native.contains(BEGIN));
                return;
            };
            let (before, span, after) = authored_span(native);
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
            check_masks(span, ending, 3);
        },
    );
}

fn compatible(label: &str, ending: Option<&str>) {
    let project = ending.map(|ending| {
        let probe = probe(ending);
        edit_template(ENDER, "machine_end_gcode", |template| {
            format!("{}\n{probe}", template.trim_end_matches('\n'))
        })
    });
    compare_project(project.as_deref().unwrap_or(ENDER), label, |native| {
        let Some(ending) = ending else {
            assert!(!native.contains(BEGIN));
            return;
        };
        let (body, _) = native.split_once("; EXECUTABLE_BLOCK_END\n").unwrap();
        let (_, span, _) = authored_span(body);
        check_masks(span, ending, 1);
    });
}

fn probe(ending: &str) -> String {
    let mut probe = BEGIN.to_owned();
    for line in MASKS
        .map(|mask| format!("{mask} authored {TOKEN}"))
        .into_iter()
        .chain([
            NEAR_MASK.to_owned(),
            format!("; INLINE_LENGTH {TOKEN}/{TOKEN}/{NEAR_TOKEN}"),
        ])
    {
        if line.contains('[') {
            // Literal bracketed units are not legacy template variables.
            write!(
                probe,
                "{{{}}}{ending}",
                serde_json::to_string(&line).unwrap()
            )
            .unwrap();
        } else {
            write!(probe, "{line}{ending}").unwrap();
        }
    }
    probe.push_str(END);
    probe
}

fn edit_template(project: &[u8], key: &str, edit: impl Fn(&str) -> String) -> Vec<u8> {
    rewrite_project(project, |name, content| {
        if name != "Metadata/project_settings.config" {
            return content.to_owned();
        }
        let mut settings: serde_json::Value = serde_json::from_str(content).unwrap();
        settings[key] = edit(settings[key].as_str().unwrap()).into();
        serde_json::to_string(&settings).unwrap()
    })
}

fn authored_span(native: &str) -> (&str, &str, &str) {
    assert_eq!(native.matches(BEGIN).count(), 1);
    assert_eq!(native.matches(END).count(), 1);
    let (before, rest) = native.split_once(BEGIN).unwrap();
    let (span, after) = rest.split_once(END).unwrap();
    (before, span, after)
}

fn check_masks(span: &str, ending: &str, filaments: usize) {
    let mut lines = span.split_inclusive('\n');
    for mask in MASKS {
        let line = lines.next().unwrap();
        let values = line.strip_prefix(mask).unwrap().strip_prefix(' ').unwrap();
        let values = values.strip_suffix('\n').unwrap();
        assert!(
            !values.ends_with('\r'),
            "rewritten mask retained CR: {line:?}"
        );
        let mut fields = values.split(", ");
        assert_eq!(
            fields.clone().count(),
            if mask.starts_with("; total") {
                1
            } else {
                filaments
            }
        );
        assert!(fields.all(|field| field.parse::<f64>().is_ok()), "{line:?}");
    }
    assert_eq!(lines.next(), Some(format!("{NEAR_MASK}{ending}").as_str()));
    let inline = lines.next().unwrap().strip_suffix(ending).unwrap();
    let inline = inline.strip_prefix("; INLINE_LENGTH ").unwrap();
    let (first, rest) = inline.split_once('/').unwrap();
    assert!(first.parse::<f64>().unwrap() > 0.0);
    assert_eq!(rest, format!("{first}/{NEAR_TOKEN}"));
    assert_eq!(lines.next(), None);
}
