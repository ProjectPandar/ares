use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read},
    path::Path,
};

use serde_json::json;
use zip::ZipArchive;

use super::{
    PROJECT_SETTINGS, SAVED_PROJECT, edit_project_settings_json, normalize_stderr_warnings,
    rewrite_3mf_member, run_both, work_root,
};
use crate::runner::{OrcaRunner, repo_root};

const LAYER_CONFIG_RANGES: &str = "Metadata/layer_config_ranges.xml";

fn argv(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

fn read_zip_member(path: &Path, member: &str) -> Option<String> {
    let bytes = fs::read(path).unwrap();
    let mut reader = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut entry = reader.by_name(member).ok()?;
    let mut text = String::new();
    entry.read_to_string(&mut text).unwrap();
    Some(text)
}

fn ranges_xml(options: &[(&str, &str)]) -> Vec<u8> {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<objects>\n <object id=\"1\">\n  <range min_z=\"0\" max_z=\"2\">",
    );
    for (key, value) in options {
        xml.push_str(&format!("\n   <option opt_key=\"{key}\">{value}</option>"));
    }
    xml.push_str("\n  </range>\n </object>\n</objects>");
    xml.into_bytes()
}

#[test]
fn layer_config_ranges_preserve_non_region_and_legacy_options_on_export_3mf() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let base = repo_root().join(SAVED_PROJECT);
    let cases: &[(&str, &[(&str, &str)])] = &[
        (
            "non-region-options",
            &[
                ("layer_height", "0.16"),
                ("enable_prime_tower", "1"),
                ("seam_position", "rear"),
                ("enable_support", "1"),
                ("support_type", "tree(auto)"),
                ("support_angle", "15"),
            ],
        ),
        (
            "legacy-and-substituted-range-options",
            &[
                ("timelapse_no_toolhead", "2"),
                ("enable_arc_fitting", "true"),
                ("seam_position", "bogus_seam"),
                ("wall_loops", "3"),
            ],
        ),
    ];
    for (label, options) in cases {
        let xml = ranges_xml(options);
        let project = rewrite_3mf_member(&base, LAYER_CONFIG_RANGES, |_| xml.clone());
        let root = work_root(&format!("pcw2-lcr-{label}-"));
        let args = argv(&[
            "--export-3mf",
            "exported.3mf",
            "--outputdir",
            "out",
            "input.3mf",
        ]);
        let (native, ares) = run_both(&runner, &root, &args, "out/result.json", |cwd| {
            fs::write(cwd.join("input.3mf"), &project).unwrap();
        });
        assert_eq!(ares.code, native.code, "{label} exit code in {root:?}");
        assert_eq!(
            normalize_stderr_warnings(&ares.stderr),
            normalize_stderr_warnings(&native.stderr),
            "{label} stderr in {root:?}"
        );
        assert_eq!(
            ares.result_json, native.result_json,
            "{label} result.json in {root:?}"
        );
        let native_xml = read_zip_member(&native.cwd.join("out/exported.3mf"), LAYER_CONFIG_RANGES);
        let ares_xml = read_zip_member(&ares.cwd.join("out/exported.3mf"), LAYER_CONFIG_RANGES);
        assert_eq!(
            ares_xml, native_xml,
            "{label} exported layer_config_ranges.xml in {root:?}"
        );
    }
}

#[test]
fn layer_config_ranges_dedup_substitution_across_members_preserves_range_option() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let base = repo_root().join(SAVED_PROJECT);
    let with_ps = rewrite_3mf_member(&base, PROJECT_SETTINGS, |bytes| {
        edit_project_settings_json(
            bytes.unwrap(),
            &[("seam_position", json!("bogus_seam"))],
            &[],
        )
    });
    let root = work_root("pcw2-lcr-dedup-");
    let temp_ps = root.join("base_ps.3mf");
    fs::write(&temp_ps, &with_ps).unwrap();
    let project = rewrite_3mf_member(&temp_ps, LAYER_CONFIG_RANGES, |_| {
        ranges_xml(&[("seam_position", "bogus_seam"), ("enable_support", "1")])
    });
    let args = argv(&[
        "--export-3mf",
        "exported.3mf",
        "--outputdir",
        "out",
        "input.3mf",
    ]);
    let (native, ares) = run_both(&runner, &root, &args, "out/result.json", |cwd| {
        fs::write(cwd.join("input.3mf"), &project).unwrap();
    });
    assert_eq!(ares.code, native.code, "dedup exit code in {root:?}");
    assert_eq!(
        normalize_stderr_warnings(&ares.stderr),
        normalize_stderr_warnings(&native.stderr),
        "dedup stderr in {root:?}"
    );
    assert_eq!(
        ares.result_json, native.result_json,
        "dedup result.json in {root:?}"
    );
    let native_xml = read_zip_member(&native.cwd.join("out/exported.3mf"), LAYER_CONFIG_RANGES);
    let ares_xml = read_zip_member(&ares.cwd.join("out/exported.3mf"), LAYER_CONFIG_RANGES);
    assert_eq!(
        ares_xml, native_xml,
        "dedup exported layer_config_ranges.xml in {root:?}"
    );
}
