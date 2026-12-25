//! `--export-slicedata` and slicedata action-order conflicts on `--slice N --export-3mf`
//! (`OrcaSlicer.cpp:1141-1148,7245-7261,8383-8405`).
#![cfg(target_os = "linux")]

use std::{collections::BTreeMap, ffi::OsString, fs, path::Path};

use super::super::compare_sliced_archives;
use super::options_support::{ARCHIVE, TWO, X1C, args, run_bin, stl_inputs};
use crate::{
    case_support::direct_stl_slice::inventory,
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn export_slicedata_on_saved_and_stl_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("export-slicedata");
    let one = repo_root().join(X1C);
    for (label, debug, selector) in [
        ("one-s0", "0", "0"),
        ("one-s1", "0", "1"),
        ("one-tab", "4", "1"),
    ] {
        compare_export(
            &runner,
            &root.join(label),
            &args(
                &[
                    "--debug",
                    debug,
                    "--export-slicedata",
                    "out/cache",
                    "--slice",
                    selector,
                ],
                &["--outputdir", "out", "--export-3mf", ARCHIVE],
                &one,
            ),
            (0, &[1], true, &[1], true),
        );
    }
    compare_export(
        &runner,
        &root.join("one-missing-root"),
        &args(
            &[
                "--debug",
                "0",
                "--export-slicedata",
                "missing/cache",
                "--slice",
                "1",
            ],
            &["--outputdir", "out", "--export-3mf", ARCHIVE],
            &one,
        ),
        (203, &[1], false, &[], false),
    );
    compare_export(
        &runner,
        &root.join("one-after-slice"),
        &args(
            &["--debug", "0", "--slice", "1", "--outputdir", "out"],
            &[
                "--export-3mf",
                ARCHIVE,
                "--export-slicedata",
                "missing/cache",
            ],
            &one,
        ),
        (0, &[1], true, &[], false),
    );

    let two = repo_root().join(TWO);
    for (selector, plates) in [("0", &[1, 2][..]), ("1", &[1][..]), ("2", &[2][..])] {
        compare_export(
            &runner,
            &root.join(format!("two-s{selector}")),
            &args(
                &[
                    "--debug",
                    "0",
                    "--export-slicedata",
                    "out/cache",
                    "--slice",
                    selector,
                ],
                &["--outputdir", "out", "--export-3mf", ARCHIVE],
                &two,
            ),
            (0, plates, true, plates, true),
        );
    }
    compare_export(
        &runner,
        &root.join("two-missing-root"),
        &args(
            &[
                "--debug",
                "0",
                "--export-slicedata",
                "missing/cache",
                "--slice",
                "0",
            ],
            &["--outputdir", "out", "--export-3mf", ARCHIVE],
            &two,
        ),
        (203, &[1], false, &[], false),
    );

    let (settings, filament, stl) = stl_inputs();
    let presets = [
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
    ];
    for (selector, plates) in [("0", &[1][..]), ("1", &[1][..]), ("2", &[][..])] {
        let mut extra = vec!["--outputdir", "out", "--export-3mf", ARCHIVE];
        extra.extend(presets);
        compare_export(
            &runner,
            &root.join(format!("stl-s{selector}")),
            &args(
                &[
                    "--debug",
                    "0",
                    "--export-slicedata",
                    "out/cache",
                    "--slice",
                    selector,
                ],
                &extra,
                &stl,
            ),
            (0, plates, true, plates, true),
        );
    }
    let mut missing_extra = vec!["--outputdir", "out", "--export-3mf", ARCHIVE];
    missing_extra.extend(presets);
    compare_export(
        &runner,
        &root.join("stl-missing-root"),
        &args(
            &[
                "--debug",
                "0",
                "--export-slicedata",
                "missing/cache",
                "--slice",
                "1",
            ],
            &missing_extra,
            &stl,
        ),
        (203, &[1], false, &[], false),
    );
}

#[test]
fn slicedata_conflict_before_and_after_slice_on_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("slicedata-conflicts");
    let one = repo_root().join(X1C);
    let (settings, filament, stl) = stl_inputs();
    let stl_presets = [
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
    ];
    for (prefix, input, extra_presets) in [
        ("one", one.as_path(), &[][..]),
        ("stl", stl.as_path(), &stl_presets[..]),
    ] {
        for (label, flags, plates, cache_plates) in [
            (
                "before",
                vec![
                    "--debug",
                    "0",
                    "--load-slicedata",
                    "cache",
                    "--export-slicedata",
                    "out/cache",
                    "--slice",
                    "1",
                    "--outputdir",
                    "out",
                    "--export-3mf",
                    ARCHIVE,
                ],
                &[][..],
                &[][..],
            ),
            (
                "load-slice-export",
                vec![
                    "--debug",
                    "0",
                    "--load-slicedata",
                    "cache",
                    "--slice",
                    "1",
                    "--export-slicedata",
                    "out/cache",
                    "--outputdir",
                    "out",
                    "--export-3mf",
                    ARCHIVE,
                ],
                &[1][..],
                &[][..],
            ),
            (
                "export-slice-load",
                vec![
                    "--debug",
                    "0",
                    "--export-slicedata",
                    "out/cache",
                    "--slice",
                    "1",
                    "--load-slicedata",
                    "cache",
                    "--outputdir",
                    "out",
                    "--export-3mf",
                    ARCHIVE,
                ],
                &[1][..],
                &[1][..],
            ),
        ] {
            let case = root.join(format!("{prefix}-{label}"));
            for side in ["native", "ares"] {
                fs::create_dir_all(case.join(side).join("cwd/cache")).unwrap();
            }
            compare_export(
                &runner,
                &case,
                &args(&flags, extra_presets, input),
                (254, plates, false, cache_plates, true),
            );
        }
    }
}

fn compare_export(
    runner: &OrcaRunner,
    root: &Path,
    argv: &[OsString],
    (exit, plates, has_archive, cache_plates, create_cache_dir): (i32, &[u32], bool, &[u32], bool),
) {
    for side in ["native", "ares"] {
        let out = root.join(side).join("cwd/out");
        fs::create_dir_all(&out).unwrap();
        if create_cache_dir {
            fs::create_dir_all(out.join("cache")).unwrap();
        }
    }
    let native = run_bin(runner.bin(), root, "native", argv);
    let ares = run_bin(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    assert_eq!(native.status.code(), Some(exit), "Native at {root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "Ares at {root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr at {root:?}");
    let [native_out, ares_out] = ["native", "ares"].map(|s| root.join(s).join("cwd/out"));
    let non_cache = |dir: &Path| {
        inventory(dir)
            .into_iter()
            .filter(|entry| entry != "cache" && !entry.starts_with("cache/"))
            .collect::<Vec<_>>()
    };
    let mut expected = vec!["result.json".to_owned()];
    if has_archive {
        expected.push(ARCHIVE.to_owned());
    }
    expected.extend(plates.iter().map(|p| format!("plate_{p}.gcode")));
    expected.sort_unstable();
    assert_eq!(non_cache(&native_out), expected, "Native out at {root:?}");
    assert_eq!(non_cache(&ares_out), expected, "Ares out at {root:?}");
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_out.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_out.join("result.json")).unwrap()),
        "result.json at {root:?}"
    );
    for plate in plates {
        let file = format!("plate_{plate}.gcode");
        compare_ordered_bytes_generator_only(
            &fs::read(native_out.join(&file)).unwrap(),
            &fs::read(ares_out.join(&file)).unwrap(),
        )
        .unwrap_or_else(|error| panic!("{file} at {root:?}: {error}"));
    }
    if has_archive {
        if plates.is_empty() {
            let native_path = native_out.join(ARCHIVE);
            let ares_path = ares_out.join(ARCHIVE);
            crate::case_support::export_3mf::compare_archive_members(
                &crate::case_support::export_3mf::archive_members(&native_path),
                &crate::case_support::export_3mf::archive_members(&ares_path),
                &ares_path,
            );
        } else {
            compare_sliced_archives(&native_out.join(ARCHIVE), &ares_out.join(ARCHIVE));
        }
    }
    let native_cache = read_cache_tree(&native_out.join("cache"));
    let ares_cache = read_cache_tree(&ares_out.join("cache"));
    assert_eq!(ares_cache, native_cache, "slicedata cache at {root:?}");
    let mut expected_plates: Vec<u32> = cache_plates.to_vec();
    expected_plates.sort_unstable();
    let actual_plates: Vec<u32> = ares_cache.keys().copied().collect();
    assert_eq!(actual_plates, expected_plates, "cache plates at {root:?}");
}

fn read_cache_tree(root: &Path) -> BTreeMap<u32, BTreeMap<String, Vec<u8>>> {
    let mut tree = BTreeMap::new();
    let Ok(plates) = fs::read_dir(root) else {
        return tree;
    };
    for plate in plates.flatten() {
        let Ok(id) = plate.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let mut files = BTreeMap::new();
        for file in fs::read_dir(plate.path()).unwrap().flatten() {
            files.insert(
                file.file_name().to_string_lossy().into_owned(),
                fs::read(file.path()).unwrap(),
            );
        }
        tree.insert(id, files);
    }
    tree
}
