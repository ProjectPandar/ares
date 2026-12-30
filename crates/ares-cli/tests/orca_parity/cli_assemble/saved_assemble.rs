use std::{fs, path::Path};

use super::{
    route_harness::{assert_equal_outputs, parity_fixture, preset_paths, run_ares, run_native},
    shared_mesh::rewrite_zip,
};
use crate::{
    case_support::export_3mf::{archive_members, compare_archive_members},
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

fn pair_dirs(name: &str) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("assemble-saved-{name}-"))
        .tempdir()
        .unwrap();
    let n = dir.path().join("native");
    let a = dir.path().join("ares");
    fs::create_dir_all(&n).unwrap();
    fs::create_dir_all(&a).unwrap();
    (dir, n, a)
}

fn write_pair(n: &Path, a: &Path, rel: &str, bytes: &[u8]) {
    for root in [n, a] {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, bytes).unwrap();
    }
}

#[test]
fn assemble_saved_two_plates_slice_2_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = fs::read(parity_fixture("custom-gcode-overview/two-plates.3mf")).unwrap();
    let cases: &[(&str, &[&str], i32)] = &[
        ("default", &["--assemble", "--slice", "2", "in/p.3mf"], 206),
        (
            "arrange-0",
            &["--assemble", "--arrange", "0", "--slice", "2", "in/p.3mf"],
            206,
        ),
        (
            "arrange-1",
            &["--assemble", "--arrange", "1", "--slice", "2", "in/p.3mf"],
            0,
        ),
    ];
    for &(name, args, expected_code) in cases {
        let label = format!("d11-two-plates-s2-{name}");
        let (_tmp, n, a) = pair_dirs(&label);
        write_pair(&n, &a, "in/p.3mf", &fixture);
        let native = run_native(&runner, &n, args);
        let ares = run_ares(&a, None, args);
        assert_eq!(native.code, Some(expected_code), "{label}: native code");
        assert_equal_outputs(&label, &native, &ares);
        assert_eq!(ares.log_lines, native.log_lines, "{label}: run.log lines");
    }
}

#[test]
fn assemble_saved_two_object_arrange_1_clamps_wipe_tower() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = fs::read(parity_fixture("bbl-layer-object-labels/two-object.3mf")).unwrap();
    let label = "d12-two-object-arr1-s1";
    let (_tmp, n, a) = pair_dirs(label);
    write_pair(&n, &a, "in/p.3mf", &fixture);
    let args = ["--assemble", "--arrange", "1", "--slice", "1", "in/p.3mf"];
    let native = run_native(&runner, &n, &args);
    let ares = run_ares(&a, None, &args);
    assert_eq!(native.code, Some(0), "{label}: native code");
    assert_equal_outputs(label, &native, &ares);
    assert_eq!(ares.log_lines, native.log_lines, "{label}: run.log lines");
}

type Members = Vec<(String, Vec<u8>)>;

/// `bbs_3mf.cpp:8589-8619` still walks the plate entries of the two loaded objects and takes the
/// id of the one that `--assemble` removed from `objects_data.end()`, so that record is garbage.
fn without_removed_instance(mut members: Members) -> Members {
    const END: &str = "    </model_instance>\n";
    let (_, bytes) = members
        .iter_mut()
        .find(|(name, _)| name == "Metadata/model_settings.config")
        .unwrap();
    let mut text = String::from_utf8(std::mem::take(bytes)).unwrap();
    let start = text.rfind("    <model_instance>\n").unwrap();
    let end = start + text[start..].find(END).unwrap() + END.len();
    assert!(text[start..end].contains(r#"key="identify_id" value="0""#));
    text.replace_range(start..end, "");
    *bytes = text.into_bytes();
    members
}

#[test]
fn assemble_export_of_a_project_with_assembly_items_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let source = fs::read(parity_fixture("bbl-layer-object-labels/two-object.3mf")).unwrap();
    let project = rewrite_zip(&source, |name, data| {
        if name != "Metadata/model_settings.config" {
            return data;
        }
        String::from_utf8(data)
            .unwrap()
            .replace(
                "</config>",
                r#"  <assemble>
   <assemble_item object_id="4" instance_id="0" transform="1 0 0 0 1 0 0 0 1 0 0 0" offset="0 0 0" />
   <assemble_item object_id="2" instance_id="0" transform="1 0 0 0 1 0 0 0 1 30 0 0" offset="0 0 0" />
  </assemble>
</config>"#,
            )
            .into_bytes()
    });
    let label = "two-object-assembly-items";
    let (_tmp, n, a) = pair_dirs(label);
    write_pair(&n, &a, "in/p.3mf", &project);
    let args = ["--assemble", "--export-3mf", "out.3mf", "in/p.3mf"];
    let native = run_native(&runner, &n, &args);
    let ares = run_ares(&a, None, &args);
    assert_eq!(native.code, Some(0), "{label}: native code");
    assert_eq!(ares.code, native.code, "{label}: {}", ares.stderr);
    assert_eq!(ares.stderr, native.stderr, "{label}: stderr");
    assert_eq!(
        result_comparison_bytes(&ares.files["result.json"]),
        result_comparison_bytes(&native.files["result.json"]),
        "{label}: result.json"
    );
    let actual = a.join("out/out.3mf");
    compare_archive_members(
        &without_removed_instance(archive_members(&n.join("out/out.3mf"))),
        &archive_members(&actual),
        &actual,
    );
}

#[test]
fn assemble_export_with_loaded_filaments_keeps_the_filament_map() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = fs::read(parity_fixture("bbl-layer-object-labels/two-object.3mf")).unwrap();
    let (_, filament) = preset_paths();
    let filaments = format!("{filament};{filament}");
    let (_tmp, n, a) = pair_dirs("two-object-loaded-filaments");
    write_pair(&n, &a, "in/p.3mf", &fixture);
    let args = [
        "--assemble",
        "--arrange",
        "1",
        "--load-filaments",
        &filaments,
        "--export-3mf",
        "out.3mf",
        "in/p.3mf",
    ];
    let native = run_native(&runner, &n, &args);
    let ares = run_ares(&a, None, &args);
    assert_eq!(native.code, Some(0));
    assert_eq!(ares.code, native.code, "{}", ares.stderr);
    let filament_map = |root: &Path| {
        let members = archive_members(&root.join("out/out.3mf"));
        let (_, bytes) = members
            .iter()
            .find(|(name, _)| name == "Metadata/project_settings.config")
            .unwrap();
        serde_json::from_slice::<serde_json::Value>(bytes).unwrap()["filament_map"].clone()
    };
    assert_eq!(filament_map(&n), serde_json::json!(["1", "1"]));
    assert_eq!(filament_map(&a), filament_map(&n));
}
