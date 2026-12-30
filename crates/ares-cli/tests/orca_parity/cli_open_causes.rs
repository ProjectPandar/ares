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
use super::export_3mf_model_settings::object_record_permutation;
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
    let input = fixture("planar-cut/split-floating-off.3mf");
    let filament = fixture("direct-stl-process-compatibility/filament_2.json");
    let argv = os(&[
        "--debug",
        "0",
        "--outputdir",
        "out",
        "--orient",
        "2",
        "--load-filaments",
        &filament,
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
    let _ = run_pair("passive-slicedata-defined", &argv, true);
}

#[test]
fn no_action_prints_diagnostic_and_exits_one_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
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
    let root = root_for("no-action-help");
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(native.status.code(), Some(1), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    let first_line = |output: &std::process::Output| -> String {
        String::from_utf8_lossy(&output.stderr)
            .lines()
            .next()
            .unwrap_or_default()
            .to_owned()
    };
    assert_eq!(
        first_line(&ares),
        "Neither DISPLAY nor a Wayland socket found, GUI mode not available.",
        "{root:?}"
    );
    assert_eq!(first_line(&ares), first_line(&native), "{root:?}");
    let inventory_for = |engine: &str| inventory(&root.join(engine).join("cwd"));
    assert_eq!(inventory_for("ares"), inventory_for("native"), "{root:?}");
}

#[test]
fn parser_negative_percent_value_matches_native_text() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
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
    let root = root_for("parser-negative-percent");
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(native.status.code(), Some(254), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(
        String::from_utf8_lossy(&ares.stderr).lines().next(),
        Some("Invalid option --10%"),
        "{root:?}"
    );
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let inventory_for = |engine: &str| inventory(&root.join(engine).join("cwd"));
    assert_eq!(inventory_for("ares"), inventory_for("native"), "{root:?}");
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
        if name.ends_with(".json")
            && let Ok(value) = serde_json::from_slice::<serde_json::Value>(&body)
        {
            body = serde_json::to_vec(&value).unwrap();
        }
        out.insert(name, body);
    }
    out
}

fn assert_archive_members_equal(
    ares: &BTreeMap<String, Vec<u8>>,
    native: &BTreeMap<String, Vec<u8>>,
    root: &Path,
) {
    assert_eq!(
        ares.keys().collect::<Vec<_>>(),
        native.keys().collect::<Vec<_>>()
    );
    for (name, native_member) in native {
        let ares_member = &ares[name];
        if ares_member != native_member
            && !object_record_permutation(name, native_member, ares_member)
        {
            panic!("{name} differs; {root:?}");
        }
    }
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
    assert_archive_members_equal(&ares, &native, &root);

    let project = fixture("tpmsd-anchoring-contraction/top7-multiline2.3mf");
    let seed = fixture("stl-repair-remesh/seed1027.stl");
    let filament = fixture("direct-stl-process-compatibility/filament_1.json");
    let argv = os(&[
        "--debug",
        "0",
        "--outputdir",
        "out",
        "--export-3mf",
        "project.3mf",
        "--load-filaments",
        &filament,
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
    assert_archive_members_equal(&ares, &native, &root);
}
