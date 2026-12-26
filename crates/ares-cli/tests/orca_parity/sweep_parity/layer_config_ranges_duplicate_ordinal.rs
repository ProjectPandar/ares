//! Format/bbs_3mf.cpp:3075-3105: duplicate `<object id="N">` entries in
//! `Metadata/layer_config_ranges.xml` retain the first non-empty range set
//! and skip subsequent duplicates without error or substitution parsing.

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use super::{normal_gcode, temp_root};
use crate::{
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

fn patch_lcr(base: &[u8], lcr_xml: &str) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            if name == "Metadata/layer_config_ranges.xml" {
                continue;
            }
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        writer
            .start_file("Metadata/layer_config_ranges.xml", options)
            .unwrap();
        writer.write_all(lcr_xml.as_bytes()).unwrap();
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn compare_slice_ignoring_boost_log(runner: &OrcaRunner, root: &Path, argv: &[OsString]) {
    let native = run(runner.bin(), root, "native", argv);
    let native_cwd = root.join("native/cwd");
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native failed at {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout differs at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs at {root:?}");
    let mut native_files = inventory(&native_cwd);
    native_files.retain(|name| name != "00000.log");
    let mut ares_files = inventory(&ares_cwd);
    ares_files.retain(|name| name != "00000.log");
    assert_eq!(ares_files, native_files, "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "complete report differs at {root:?}"
    );
    assert_eq!(
        normal_gcode(&ares_cwd.join("out/plate_1.gcode")),
        normal_gcode(&native_cwd.join("out/plate_1.gcode")),
        "complete G-code differs at {root:?}"
    );
}

fn check_case(label: &str, lcr_xml: &str) -> Vec<u8> {
    let base =
        fs::read(repo_root().join("tests/parity/modifier-bottom-shell/classic-four.3mf")).unwrap();
    let project = patch_lcr(&base, lcr_xml);
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return project;
    };
    let root = temp_root(&format!("lcr-dup-ordinal-{label}-"));
    let input = root.join("input.3mf");
    fs::write(&input, &project).unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    compare_slice_ignoring_boost_log(&runner, &root, &argv);
    project
}

#[test]
fn duplicate_object_ordinal_retains_first_entry_matches_native() {
    let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<objects>
  <object id="1">
    <range min_z="0" max_z="3">
      <option opt_key="layer_height">0.16</option>
      <option opt_key="wall_loops">4</option>
    </range>
  </object>
  <object id="1">
    <range min_z="0" max_z="3">
      <option opt_key="layer_height">0.28</option>
      <option opt_key="wall_loops">2</option>
    </range>
  </object>
</objects>
"#;
    check_case("retains-first", xml);
}

#[test]
fn duplicate_object_ordinal_skips_duplicate_substitutions_matches_native() {
    let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<objects>
  <object id="1">
    <range min_z="0" max_z="3">
      <option opt_key="layer_height">0.16</option>
    </range>
  </object>
  <object id="1">
    <range min_z="0" max_z="3">
      <option opt_key="layer_height">0.28</option>
      <option opt_key="sparse_infill_pattern">bogus</option>
    </range>
  </object>
</objects>
"#;
    let project = check_case("skips-dup-subst", xml);
    let substitutions = ares_core::project_config_substitutions(&project).unwrap();
    assert!(
        substitutions.iter().all(|s| s.old_value != "bogus"),
        "duplicate ordinal must not record substitutions: {substitutions:?}"
    );
}

#[test]
fn empty_first_ordinal_allows_subsequent_nonempty_ordinal_matches_native() {
    let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<objects>
  <object id="1"></object>
  <object id="1">
    <range min_z="0" max_z="3">
      <option opt_key="layer_height">0.16</option>
      <option opt_key="wall_loops">4</option>
    </range>
  </object>
</objects>
"#;
    check_case("empty-first", xml);
}

#[test]
fn single_ordinal_plus_out_of_range_control_matches_native() {
    let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<objects>
  <object id="1">
    <range min_z="0" max_z="3">
      <option opt_key="layer_height">0.16</option>
      <option opt_key="wall_loops">3</option>
    </range>
  </object>
  <object id="9">
    <range min_z="0" max_z="3">
      <option opt_key="layer_height">0.24</option>
    </range>
  </object>
</objects>
"#;
    check_case("oor-control", xml);
}
