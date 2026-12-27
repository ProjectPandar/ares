use std::fs;

use serde_json::{Value, json};

use super::{FIRST, OrcaRunner, paired, root};
use crate::{case_support::export_3mf_sliced_rejection::rewrite_project, runner::repo_root};

const NEGATIVE: &str = "negative-volume-seam-occlusion/negative-target.3mf";
const NONPRINTABLE: &str = "partial-volume/nonprintable-inside.3mf";

fn witness(runner: &OrcaRunner, tag: &str, plate_spiral: bool, project_spiral: bool) {
    let root = root(&format!("result-{tag}-"));
    let source = fs::read(repo_root().join("tests/parity").join(NEGATIVE)).unwrap();
    let project = rewrite_project(&source, |name, text| match name {
        "Metadata/model_settings.config" if plate_spiral => {
            let replaced = text.replacen(
                "  </plate>",
                "    <metadata key=\"spiral_mode\" value=\"true\"/>\n  </plate>",
                1,
            );
            assert_ne!(replaced, text);
            replaced
        }
        "Metadata/project_settings.config" if project_spiral => {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            settings["spiral_mode"] = json!("1");
            settings.to_string()
        }
        _ => text.to_owned(),
    });
    fs::write(root.join("project.3mf"), project).unwrap();
    paired(runner, &root, (tag, "1"), &[], (0, FIRST, None));
}

#[test]
fn report_settings_follow_global_spiral_normalization() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (tag, plate_spiral, project_spiral) in [
        ("default", false, false),
        ("plate-spiral", true, false),
        ("project-spiral", false, true),
        ("both-spiral", true, true),
    ] {
        witness(&runner, tag, plate_spiral, project_spiral);
    }
}

#[test]
fn empty_print_refusal_reports_settings_after_volume_checks() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (tag, flags, expected_code) in [
        ("empty-after-checks", &["--arrange", "0"][..], 206),
        ("early-volume-gate", &["--arrange", "1"][..], 206),
    ] {
        let root = root(&format!("result-{tag}-"));
        fs::copy(
            repo_root().join("tests/parity").join(NONPRINTABLE),
            root.join("project.3mf"),
        )
        .unwrap();
        paired(
            &runner,
            &root,
            (tag, "1"),
            flags,
            (expected_code, &[], None),
        );
    }
}
