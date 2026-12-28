use serde_json::json;

use crate::runner::{OrcaRunner, repo_root};

use super::support::{
    SAVED_PRISM, SAVED_TWO_OBJ, case_root, compare_parity, saved_input, write_modified_settings_3mf,
};

const ACTIONS: [(&str, &[&str]); 4] = [
    ("export-stl", &["--export-stl", "--outputdir", "out"]),
    ("export-stls", &["--export-stls", "out"]),
    ("info", &["--info"]),
    ("inspect-mesh", &["--inspect-mesh"]),
];

#[test]
fn bed_override_recenters_saved_project_across_export_stl_info_and_inspect_mesh() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let prism = saved_input(SAVED_PRISM);
    let two_obj = saved_input(SAVED_TWO_OBJ);

    for (src_label, src) in [("prism", &prism), ("two-obj", &two_obj)] {
        for (opt_label, opts) in [
            (
                "small",
                &["--printable-area", "0x0,150x0,150x150,0x150"][..],
            ),
            ("grow", &["--printable-area", "0x0,300x0,300x300,0x300"][..]),
            ("ex", &["--bed-exclude-area", "0x0,20x0,20x20,0x20"][..]),
            ("tall", &["--printable-height", "100"][..]),
            (
                "offset",
                &["--printable-area", "10x10,260x10,260x260,10x260"][..],
            ),
        ] {
            for (act_label, action) in ACTIONS {
                compare_parity(
                    &runner,
                    &format!("{src_label}-{act_label}-{opt_label}"),
                    (action, opts),
                    std::slice::from_ref(src),
                    0,
                );
            }
        }
    }

    let root = case_root("timelapse-fixture");
    let smooth_tl = write_modified_settings_3mf(&root, "smooth-tl.3mf", SAVED_PRISM, |obj| {
        obj.insert("timelapse_type".to_owned(), json!("1"));
        obj.insert("enable_prime_tower".to_owned(), json!("1"));
    });
    let tl_opts = &[
        "--enable-timelapse",
        "--printable-area",
        "0x0,150x0,150x150,0x150",
    ];
    for (act_label, action) in [
        ("export-stls", &["--export-stls", "out"][..]),
        ("inspect-mesh", &["--inspect-mesh"][..]),
    ] {
        compare_parity(
            &runner,
            &format!("smooth-tl-{act_label}"),
            (action, tl_opts),
            std::slice::from_ref(&smooth_tl),
            0,
        );
    }
}

#[test]
fn uptodate_and_machine_switch_adapt_bed_on_export_stl_and_inspect_mesh() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("uptodate-fixture");
    let mod_bed = write_modified_settings_3mf(&root, "mod-bed.3mf", SAVED_PRISM, |obj| {
        obj.insert(
            "printable_area".to_owned(),
            json!(["0x0", "200x0", "200x200", "0x200"]),
        );
    });
    for (act_label, action) in ACTIONS {
        compare_parity(
            &runner,
            &format!("uptodate-{act_label}"),
            (action, &["--uptodate"]),
            std::slice::from_ref(&mod_bed),
            0,
        );
    }

    let prism = saved_input(SAVED_PRISM);
    let a1m = repo_root().join("tests/parity/cli-explicit-machine-limits/machine.json");
    let ender = repo_root().join("tests/parity/cli-saved-project-family/machine.json");
    let a1m_str = a1m.to_string_lossy().into_owned();
    let ender_str = ender.to_string_lossy().into_owned();

    for (act_label, action) in ACTIONS {
        compare_parity(
            &runner,
            &format!("a1m-{act_label}"),
            (action, &["--load-settings", &a1m_str]),
            std::slice::from_ref(&prism),
            0,
        );
        compare_parity(
            &runner,
            &format!("ender-area-{act_label}"),
            (
                action,
                &[
                    "--load-settings",
                    &ender_str,
                    "--printable-area",
                    "0x0,180x0,180x180,0x180",
                ],
            ),
            std::slice::from_ref(&prism),
            0,
        );
    }
}
