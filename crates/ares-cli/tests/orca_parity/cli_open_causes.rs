#![cfg(target_os = "linux")]
//! Open CLI causes: passive-action orientation/loading, option parser text,
//! SLA legacy correction options, and 3MF member bytes.

use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
};

use super::cli_no_check::{inventory, run};
use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

fn root_for(label: &str) -> PathBuf {
    tempfile::Builder::new()
        .prefix(&format!("cli-open-cause-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn fixture(path: &str) -> String {
    crate::runner::repo_root()
        .join("tests/parity")
        .join(path)
        .to_str()
        .unwrap()
        .to_owned()
}

fn run_pair(
    label: &str,
    argv: &[OsString],
    expect_ok: bool,
) -> (
    PathBuf,
    PathBuf,
    PathBuf,
    Option<(std::process::Output, std::process::Output)>,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return (PathBuf::new(), PathBuf::new(), PathBuf::new(), None);
    };
    let root = root_for(label);
    let native = run(runner.bin(), &root, "native", argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", argv);
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{label}: exit; native stderr={}; ares stderr={}; {root:?}",
        String::from_utf8_lossy(&native.stderr),
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        native.status.success(),
        expect_ok,
        "{label}: expected status; {root:?}"
    );
    assert_eq!(
        ares.stdout, native.stdout,
        "{label}: stdout differs; {root:?}"
    );
    assert_eq!(
        ares.stderr, native.stderr,
        "{label}: stderr differs; {root:?}"
    );
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(
        inventory(&ares_cwd),
        inventory(&native_cwd),
        "{label}: inventory; {root:?}"
    );
    let report = |cwd: &Path| fs::read(cwd.join("out/result.json")).unwrap_or_default();
    assert!(
        result_comparison_bytes(&report(&ares_cwd))
            == result_comparison_bytes(&report(&native_cwd)),
        "{label}: result.json; {root:?}"
    );
    (root, native_cwd, ares_cwd, Some((native, ares)))
}

fn os(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

#[test]
fn passive_actions_apply_transforms_and_orientation_like_native() {
    let input = fixture("shared-mesh-centering/reversed-build.3mf");
    let argv = os(&[
        "--debug",
        "0",
        "--outputdir",
        "out",
        "--orient",
        "1",
        "--min-save",
        "--top-shell-layers",
        "5",
        "--sparse-infill-density",
        "15%",
        "--rotate-y",
        "15",
        &input,
    ]);
    let (root, _, _, _) = run_pair("passive-orient", &argv, true);
    if root.as_os_str().is_empty() {
        return;
    }
    let input = fixture("stl-export-orient/fresh.stl");
    let second = fixture("stl-closed-import-repair/slice-inward-ascii.stl");
    let argv = os(&[
        "--debug",
        "0",
        "--outputdir",
        "out",
        "--orient",
        "1",
        "--allow-newer-file",
        "--wall-loops",
        "1",
        "--export-slicedata",
        "slicedata_dir",
        "--print-sequence",
        "by layer",
        &input,
        &second,
    ]);
    let _ = run_pair("passive-orient-stl", &argv, true);
}

#[test]
fn passive_slicedata_only_loads_the_project_like_native() {
    let _ = OrcaRunner::from_env().unwrap();
    let input = fixture("planar-cut/split-floating-off.3mf");
    let one = fixture("direct-stl-process-compatibility/filament_1.json");
    let two = fixture("direct-stl-process-compatibility/filament_2.json");
    let argv = os(&[
        "--debug",
        "0",
        "--outputdir",
        "out",
        "--orient",
        "2",
        "--load-filaments",
        &format!("{one};{two}"),
        "--print-sequence",
        "by object",
        "--arrange",
        "1",
        "--export-slicedata",
        "out/slicedata",
        "--layer-height",
        "0.25",
        &input,
    ]);
    let _ = run_pair("passive-slicedata-error", &argv, false);
}

#[test]
fn no_action_help_text_matches_native() {
    let input = fixture("stock-rectilinear/cube20.stl");
    let argv = os(&[
        "--debug",
        "0",
        "--outputdir",
        "out",
        "--clone-objects",
        "--slice",
        "3",
        "--wall-loops",
        "3",
        &input,
    ]);
    let _ = run_pair("no-action-help", &argv, false);
}

#[test]
fn parser_negative_percent_value_matches_native_text() {
    let input = fixture("p1s-bylayer-brim/project.3mf");
    let argv = os(&[
        "--debug",
        "0",
        "--outputdir",
        "out",
        "--export-stls",
        "--sparse-infill-density",
        "-10%",
        "--print-sequence",
        "by layer",
        &input,
    ]);
    let _ = run_pair("parser-negative-percent", &argv, false);
}

#[test]
fn sla_legacy_correction_options_match_native() {
    let input = fixture("stl-exact-repeated-corners/clean.stl");
    let argv = os(&[
        "--debug",
        "0",
        "--outputdir",
        "out",
        "--export-settings",
        "out/s.json",
        "--material-correction",
        "1,2,3",
        "--relative-correction",
        "2,2",
        &input,
    ]);
    let (root, native_cwd, ares_cwd, _) = run_pair("sla-corrections", &argv, true);
    if root.as_os_str().is_empty() {
        return;
    }
    let read = |cwd: &Path| -> serde_json::Value {
        serde_json::from_slice(&fs::read(cwd.join("out/s.json")).unwrap()).unwrap()
    };
    let (native, ares) = (read(&native_cwd), read(&ares_cwd));
    for key in ["material_correction", "relative_correction"] {
        assert_eq!(ares[key], native[key], "{key}; {root:?}");
    }
}

fn archive_members(path: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(fs::read(path).unwrap())).unwrap();
    let names: Vec<_> = (0..zip.len())
        .map(|index| zip.by_index(index).unwrap().name().to_owned())
        .collect();
    let mut out = BTreeMap::new();
    for (index, name) in names.into_iter().enumerate() {
        let mut member = zip.by_index(index).unwrap();
        let mut body = Vec::new();
        member.read_to_end(&mut body).unwrap();
        if name.ends_with(".md5") && out.contains_key(&name[..name.len() - 4]) {
            continue;
        }
        if name.ends_with(".json") {
            if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&body) {
                body = serde_json::to_vec(&value).unwrap();
            }
        }
        out.insert(name, body);
    }
    out
}

#[test]
fn exported_3mf_source_offset_and_assembled_output_match_native() {
    let stl = fixture("multiline-union/holed-prism.stl");
    let repair = fixture("stl-repair-remesh/real_f5b15a33.stl");
    let argv = os(&[
        "--debug",
        "0",
        "--outputdir",
        "out",
        "--export-3mf",
        "project.3mf",
        "--layer-height",
        "0.3",
        "--top-shell-layers",
        "2",
        "--allow-newer-file",
        &stl,
        &repair,
    ]);
    let (root, native_cwd, ares_cwd, _) = run_pair("export-3mf-offset", &argv, true);
    if root.as_os_str().is_empty() {
        return;
    }
    let native = archive_members(&native_cwd.join("out/project.3mf"));
    let ares = archive_members(&ares_cwd.join("out/project.3mf"));
    assert_eq!(ares, native, "{root:?}");

    let project = fixture("tpmsd-anchoring-contraction/top7-multiline2.3mf");
    let seed = fixture("stl-repair-remesh/seed1027.stl");
    let one = fixture("direct-stl-process-compatibility/filament_1.json");
    let two = fixture("cli-explicit-machine-limits/filament.json");
    let argv = os(&[
        "--debug",
        "0",
        "--outputdir",
        "out",
        "--export-3mf",
        "project.3mf",
        "--load-filaments",
        &format!("{one};{two}"),
        "--print-sequence",
        "by object",
        "--assemble",
        &project,
        &seed,
    ]);
    let (root, native_cwd, ares_cwd, _) = run_pair("export-3mf-assembled", &argv, true);
    if root.as_os_str().is_empty() {
        return;
    }
    let native = archive_members(&native_cwd.join("out/project.3mf"));
    let ares = archive_members(&ares_cwd.join("out/project.3mf"));
    assert_eq!(ares, native, "{root:?}");
}
