use std::{ffi::OsString, fs};

use super::{SAVED_PROJECT, rewrite_3mf_member, run_both, work_root};
use crate::runner::{OrcaRunner, repo_root};

const MODEL_SETTINGS: &str = "Metadata/model_settings.config";
const LAYER_CONFIG_RANGES: &str = "Metadata/layer_config_ranges.xml";

fn argv(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

fn inject_model_metadata(base_xml: &[u8], tag: &str, key: &str, value: &str) -> Vec<u8> {
    let xml = std::str::from_utf8(base_xml).unwrap();
    let needle = format!("</{tag}>");
    assert!(
        xml.contains(&needle),
        "missing {needle} in model_settings.config"
    );
    xml.replacen(
        &needle,
        &format!("  <metadata key=\"{key}\" value=\"{value}\"/>\n  {needle}"),
        1,
    )
    .into_bytes()
}

fn error_lines(stderr: &str) -> Vec<String> {
    stderr
        .lines()
        .filter(|line| {
            line.contains("input.3mf:")
                || line.contains("Invalid value provided for parameter")
                || line.contains("Deserializing nil")
                || line.contains("conversion of data to type")
                || line.starts_with("Error:")
                || line.starts_with("Project export")
        })
        .map(str::to_owned)
        .collect()
}

#[test]
fn model_settings_invalid_values_match_native_across_cli_routes() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let base = repo_root().join(SAVED_PROJECT);
    let cases: &[(&str, &str, &str, &str, &[&str])] = &[
        (
            "obj-bad-int-export-3mf",
            "object",
            "wall_loops",
            "abc",
            &[
                "--export-3mf",
                "exported.3mf",
                "--outputdir",
                "out",
                "input.3mf",
            ],
        ),
        (
            "obj-bad-int-slice",
            "object",
            "wall_loops",
            "abc",
            &["--slice", "0", "--outputdir", "out", "input.3mf"],
        ),
        (
            "obj-bad-int-export-settings",
            "object",
            "wall_loops",
            "abc",
            &[
                "--export-settings",
                "out/settings.json",
                "--outputdir",
                "out",
                "input.3mf",
            ],
        ),
        (
            "part-bad-int-export-3mf",
            "part",
            "wall_loops",
            "abc",
            &[
                "--export-3mf",
                "exported.3mf",
                "--outputdir",
                "out",
                "input.3mf",
            ],
        ),
        (
            "obj-bad-float-export-3mf",
            "object",
            "layer_height",
            "abc",
            &[
                "--export-3mf",
                "exported.3mf",
                "--outputdir",
                "out",
                "input.3mf",
            ],
        ),
        (
            "obj-int-overflow-export-3mf",
            "object",
            "wall_loops",
            "2147483648",
            &[
                "--export-3mf",
                "exported.3mf",
                "--outputdir",
                "out",
                "input.3mf",
            ],
        ),
        (
            "obj-nil-nonnullable-enum-export-3mf",
            "object",
            "z_hop_types",
            "nil",
            &[
                "--export-3mf",
                "exported.3mf",
                "--outputdir",
                "out",
                "input.3mf",
            ],
        ),
    ];
    for (label, tag, key, value, args) in cases {
        let project = rewrite_3mf_member(&base, MODEL_SETTINGS, |bytes| {
            inject_model_metadata(bytes.unwrap(), tag, key, value)
        });
        let root = work_root(&format!("pcw2-ms-err-{label}-"));
        let (native, ares) = run_both(&runner, &root, &argv(args), "out/result.json", |cwd| {
            fs::write(cwd.join("input.3mf"), &project).unwrap();
        });
        assert_eq!(ares.code, native.code, "{label} exit code in {root:?}");
        assert_eq!(
            error_lines(&ares.stderr),
            error_lines(&native.stderr),
            "{label} stderr in {root:?}"
        );
        assert_eq!(
            ares.result_json, native.result_json,
            "{label} result.json in {root:?}"
        );
    }
}

#[test]
fn layer_config_ranges_invalid_option_and_bounds_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let base = repo_root().join(SAVED_PROJECT);
    let bad_opt = br#"<?xml version="1.0" encoding="utf-8"?>
<objects>
 <object id="1">
  <range min_z="0" max_z="2">
   <option opt_key="layer_height">abc</option>
  </range>
 </object>
</objects>"#;
    let bad_bounds = br#"<?xml version="1.0" encoding="utf-8"?>
<objects>
 <object id="1">
  <range min_z="abc" max_z="2">
   <option opt_key="layer_height">0.2</option>
  </range>
 </object>
</objects>"#;
    let cases: &[(&str, &[u8], &[&str])] = &[
        (
            "range-bad-opt-export-3mf",
            bad_opt,
            &[
                "--export-3mf",
                "exported.3mf",
                "--outputdir",
                "out",
                "input.3mf",
            ],
        ),
        (
            "range-bad-opt-slice",
            bad_opt,
            &["--slice", "0", "--outputdir", "out", "input.3mf"],
        ),
        (
            "range-bad-bounds-export-3mf",
            bad_bounds,
            &[
                "--export-3mf",
                "exported.3mf",
                "--outputdir",
                "out",
                "input.3mf",
            ],
        ),
    ];
    for (label, xml, args) in cases {
        let project = rewrite_3mf_member(&base, LAYER_CONFIG_RANGES, |_| xml.to_vec());
        let root = work_root(&format!("pcw2-lcr-err-{label}-"));
        let (native, ares) = run_both(&runner, &root, &argv(args), "out/result.json", |cwd| {
            fs::write(cwd.join("input.3mf"), &project).unwrap();
        });
        assert_eq!(ares.code, native.code, "{label} exit code in {root:?}");
        assert_eq!(
            error_lines(&ares.stderr),
            error_lines(&native.stderr),
            "{label} stderr in {root:?}"
        );
        assert_eq!(
            ares.result_json, native.result_json,
            "{label} result.json in {root:?}"
        );
    }
}
