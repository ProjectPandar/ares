use std::fs;

use crate::runner::OrcaRunner;

use super::support::{
    ares_bin, cached_mk4, case_root, compare_case, compare_files, copy_fixture, run_side, save_mk4,
    write_cache,
};

#[test]
fn export_slicedata_after_slice_skips_cache_and_missing_root_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (_, saved) = save_mk4(&runner);
    compare_case(
        &runner,
        "after-slice-cache",
        &saved,
        &|_| {},
        (
            &[
                "--debug",
                "0",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--export-slicedata",
                "out/cache",
                "saved.3mf",
            ],
            0,
        ),
    );
    compare_case(
        &runner,
        "after-slice-missing-root",
        &saved,
        &|_| {},
        (
            &[
                "--debug",
                "0",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--export-slicedata",
                "missing/cache",
                "saved.3mf",
            ],
            0,
        ),
    );
}

#[test]
fn load_slicedata_after_slice_ignores_cache_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (saved, name, payload) = cached_mk4(&runner);
    for (case, args) in [
        (
            "before",
            vec![
                "--debug",
                "0",
                "--load-slicedata",
                "cache",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
        ),
        (
            "after",
            vec![
                "--debug",
                "0",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--load-slicedata",
                "cache",
                "saved.3mf",
            ],
        ),
    ] {
        let root = case_root(&format!("load-slicedata-{case}"));
        for side in ["native", "ares"] {
            let cwd = root.join(side);
            copy_fixture(&cwd, &saved);
            write_cache(&cwd, &name, &payload);
        }
        let native = run_side(runner.bin(), &root.join("native"), &args, &|_| {});
        let ares = run_side(ares_bin(), &root.join("ares"), &args, &|_| {});
        assert_eq!(ares.code, native.code, "{case}: {root:?}");
        assert_eq!(ares.stderr, native.stderr, "{case}: {root:?}");
        compare_files(&native.files, &ares.files, &root);
    }
}

#[test]
fn load_export_conflict_slice_between_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (saved, _, _) = cached_mk4(&runner);
    compare_case(
        &runner,
        "load-slice-export",
        &saved,
        &|cwd| fs::create_dir_all(cwd.join("cache")).unwrap(),
        (
            &[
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
                "saved.3mf",
            ],
            254,
        ),
    );
    compare_case(
        &runner,
        "export-slice-load",
        &saved,
        &|cwd| {
            fs::create_dir_all(cwd.join("cache")).unwrap();
            fs::create_dir_all(cwd.join("out/cache")).unwrap();
        },
        (
            &[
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
                "saved.3mf",
            ],
            254,
        ),
    );
}

#[test]
fn load_repetitions_conflict_slice_between_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (saved, _, _) = cached_mk4(&runner);
    compare_case(
        &runner,
        "repetitions-load-before",
        &saved,
        &|cwd| fs::create_dir_all(cwd.join("cache")).unwrap(),
        (
            &[
                "--debug",
                "0",
                "--load-slicedata",
                "cache",
                "--repetitions",
                "2",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            254,
        ),
    );
    compare_case(
        &runner,
        "repetitions-load-after",
        &saved,
        &|cwd| fs::create_dir_all(cwd.join("cache")).unwrap(),
        (
            &[
                "--debug",
                "0",
                "--repetitions",
                "2",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--load-slicedata",
                "cache",
                "saved.3mf",
            ],
            254,
        ),
    );
}
