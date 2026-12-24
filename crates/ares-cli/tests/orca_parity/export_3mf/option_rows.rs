//! Next-chain option rows: multi-STL sliced export, preset-only sliced plain
//! 3MF, unsliced metadata names, uptodate slice with outputdir and saved
//! sliced recentering.
use std::fs;
use std::path::Path;

use super::super::{OrcaRunner, archive_members, compare_archive_members};
use super::plain_multi_support::{export, plain, presets, saved_base};
use crate::case_support::export_3mf_sliced::{comparator, compare_sliced_archives};
use crate::native_wall_clock::result_comparison_bytes;
use crate::runner::repo_root;

fn compare_without_wipe_tower_bbox(native: &Path, ares: &Path) {
    let mut native = comparator::read_members(native);
    let mut ares = comparator::read_members(ares);
    comparator::exclude_wipe_tower_bbox(&mut native);
    comparator::exclude_wipe_tower_bbox(&mut ares);
    comparator::compare_members(native, ares);
}

fn compat_presets() -> (String, String) {
    let dir = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let settings = format!(
        "{};{}",
        dir.join("machine.json").display(),
        dir.join("process.json").display()
    );
    let filament = dir.join("filament.json").display().to_string();
    (settings, filament)
}

fn run(
    runner: &OrcaRunner,
    case: &str,
    args: &[&str],
    files: &[(&str, &[u8])],
) -> (
    std::process::Output,
    std::path::PathBuf,
    std::process::Output,
    std::path::PathBuf,
) {
    let base = runner.work_dir().join("option-rows").join(case);
    let argv: Vec<&str> = args
        .iter()
        .copied()
        .chain(["--export-3mf", "out.3mf"])
        .chain(files.iter().map(|(name, _)| *name))
        .collect();
    let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
    let (ares, ares_dir) = export(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    (native, native_dir, ares, ares_dir)
}

fn assert_sliced(
    runner: &OrcaRunner,
    case: &str,
    args: &[&str],
    files: &[(&str, &[u8])],
    subdir: Option<&str>,
) {
    let (native, native_dir, ares, ares_dir) = run(runner, case, args, files);
    assert!(
        native.status.success(),
        "Native {case}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert!(
        ares.status.success(),
        "Ares {case}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    let native_out = subdir.map_or_else(|| native_dir.clone(), |dir| native_dir.join(dir));
    let ares_out = subdir.map_or_else(|| ares_dir.clone(), |dir| ares_dir.join(dir));
    compare_sliced_archives(&native_out.join("out.3mf"), &ares_out.join("out.3mf"));
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_out.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_out.join("result.json")).unwrap()),
        "result.json differs for {case}"
    );
}

#[test]
fn multi_stl_sliced_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, filament) = compat_presets();
    let a = fs::read(repo_root().join("tests/parity/stl-export-orient/fresh.stl")).unwrap();
    let b = fs::read(repo_root().join("tests/parity/cube10.stl")).unwrap();
    let files: &[(&str, &[u8])] = &[("a.stl", &a), ("b.stl", &b)];
    let base = [
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
        "--slice",
        "1",
    ];
    assert_sliced(&runner, "stl2-slice1", &base, files, None);
    let mut minsave = base.to_vec();
    minsave.push("--min-save");
    assert_sliced(&runner, "stl2-slice1-minsave", &minsave, files, None);
    for (label, slice, extra) in [
        (
            "slice1-arr1rot",
            "1",
            &["--arrange", "1", "--allow-rotations"][..],
        ),
        (
            "slice0-arr1rot",
            "0",
            &["--arrange", "1", "--allow-rotations"][..],
        ),
        (
            "slice1-arr1-align",
            "1",
            &["--arrange", "1", "--align-to-y-axis=true"][..],
        ),
        (
            "slice1-arr1-avoid",
            "1",
            &["--arrange", "1", "--avoid-extrusion-cali-region=true"][..],
        ),
    ] {
        let mut args = vec![
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
            "--slice",
            slice,
        ];
        args.extend(extra);
        assert_sliced(&runner, &format!("stl2-{label}"), &args, files, None);
    }
    let mut arr0 = base.to_vec();
    arr0.extend(["--arrange", "0"]);
    let (native, native_dir, ares, ares_dir) = run(&runner, "stl2-slice1-arr0", &arr0, files);
    assert_eq!(native.status.code(), Some(204));
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares stl2 arr0: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json differs for stl2 arr0"
    );
}

#[test]
fn settings_only_and_machine_only_sliced_plain_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, _) = compat_presets();
    let machine = settings.split(';').next().unwrap();
    let input = plain();
    let files: &[(&str, &[u8])] = &[("b.3mf", &input)];
    assert_sliced(
        &runner,
        "plain-settings-only-s0",
        &["--load-settings", settings.as_str(), "--slice", "0"],
        files,
        None,
    );
    assert_sliced(
        &runner,
        "plain-machine-only-s1",
        &["--load-settings", machine, "--slice", "1"],
        files,
        None,
    );
}

type MetadataCase<'a> = (&'a str, Vec<&'a str>, Vec<(&'a str, &'a [u8])>);

#[test]
fn metadata_name_unsliced_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let (settings, filament) = presets(root);
    let plain_input = plain();
    let saved_input = saved_base(&runner, root);
    let a = fs::read(repo_root().join("tests/parity/stl-export-orient/fresh.stl")).unwrap();
    let b = fs::read(repo_root().join("tests/parity/cube10.stl")).unwrap();
    let meta = ["--metadata-name", "Foo", "--metadata-value", "Bar"];
    let mut plain_args = vec![
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
    ];
    plain_args.extend(meta);
    let mut saved_args = Vec::new();
    saved_args.extend(meta);
    let cases: Vec<MetadataCase<'_>> = vec![
        (
            "plain-meta",
            plain_args,
            vec![("b.3mf", plain_input.as_slice())],
        ),
        (
            "saved-meta",
            saved_args,
            vec![("saved.3mf", saved_input.as_slice())],
        ),
        (
            "obj-meta",
            {
                let mut args = vec![
                    "--load-settings",
                    settings.as_str(),
                    "--load-filaments",
                    filament.as_str(),
                ];
                args.extend(meta);
                args
            },
            vec![("c.obj", super::route_regressions::OBJ.as_bytes())],
        ),
        (
            "stl2-meta",
            meta.to_vec(),
            vec![("a.stl", a.as_slice()), ("b.stl", b.as_slice())],
        ),
    ];
    for (case, args, files) in cases {
        let (native, native_dir, ares, ares_dir) = run(&runner, case, &args, &files);
        assert!(
            native.status.success(),
            "Native {case}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        assert!(
            ares.status.success(),
            "Ares {case}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        compare_archive_members(
            &archive_members(&native_dir.join("out.3mf")),
            &archive_members(&ares_dir.join("out.3mf")),
            &ares_dir.join("out.3mf"),
        );
    }
}

#[test]
fn saved_sliced_export_recenters_to_printable_area_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let v3 = repo_root()
        .join("OrcaSlicer/resources/profiles/Creality/machine/Creality Ender-3 V3 0.4 nozzle.json");
    let input =
        fs::read(repo_root().join("tests/parity/interface-shells/two-region-prism.3mf")).unwrap();
    let files: &[(&str, &[u8])] = &[("S.3mf", &input)];
    let (native, native_dir, ares, ares_dir) = run(
        &runner,
        "saved-recenter-slice1",
        &[
            "--load-settings",
            v3.to_str().unwrap(),
            "--printable-area",
            "0x0,180x0,180x180,0x180",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ],
        files,
    );
    assert!(
        native.status.success(),
        "Native saved-recenter-slice1: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert!(
        ares.status.success(),
        "Ares saved-recenter-slice1: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    let native_out = native_dir.join("out");
    let ares_out = ares_dir.join("out");
    compare_without_wipe_tower_bbox(&native_out.join("out.3mf"), &ares_out.join("out.3mf"));
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_out.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_out.join("result.json")).unwrap()),
        "result.json differs for saved-recenter-slice1"
    );
}

#[test]
fn plain_uptodate_without_presets_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = plain();
    let files: &[(&str, &[u8])] = &[("b.3mf", &input)];
    let (native, native_dir, ares, ares_dir) =
        run(&runner, "plain-uptodate", &["--uptodate"], files);
    assert!(
        native.status.success(),
        "Native plain uptodate: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert!(
        ares.status.success(),
        "Ares plain uptodate: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_archive_members(
        &archive_members(&native_dir.join("out.3mf")),
        &archive_members(&ares_dir.join("out.3mf")),
        &ares_dir.join("out.3mf"),
    );
}

#[test]
fn uptodate_slice_with_presets_and_outputdir_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, filament) = compat_presets();
    let input = plain();
    let files: &[(&str, &[u8])] = &[("b.3mf", &input)];
    assert_sliced(
        &runner,
        "plain-uptodate-slice1-outputdir",
        &[
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
            "--uptodate",
            "--slice",
            "1",
            "--outputdir",
            "od",
        ],
        files,
        Some("od"),
    );
}
