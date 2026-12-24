use std::fs;

use crate::runner::OrcaRunner;

use super::support::{
    ares_bin, case_root, compare_case, compare_files, copy_stl_fixture, run_side, save_mk4,
};

#[test]
fn repeated_slice_and_actions_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (_, saved) = save_mk4(&runner);
    let two_root = case_root("two-plates");
    let two = crate::case_support::cli_cases::cli_slicedata_load::save_project(
        &runner,
        &two_root,
        super::support::TWO_PLATES,
    );
    let cases: [(&str, &[u8], Vec<&str>, i32); 10] = [
        (
            "slice-same",
            &two[..],
            vec![
                "--debug",
                "0",
                "--slice",
                "1",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            0,
        ),
        (
            "slice-last-wins",
            &two[..],
            vec![
                "--debug",
                "0",
                "--slice",
                "1",
                "--slice",
                "2",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            0,
        ),
        (
            "slice-reverse",
            &two[..],
            vec![
                "--debug",
                "0",
                "--slice",
                "2",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            0,
        ),
        (
            "mtcpp-last-wins-pass",
            &saved[..],
            vec![
                "--debug",
                "0",
                "--mtcpp",
                "1",
                "--mtcpp",
                "1000000",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            0,
        ),
        (
            "mtcpp-last-wins-fail",
            &saved[..],
            vec![
                "--debug",
                "0",
                "--mtcpp",
                "1000000",
                "--mtcpp",
                "1",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            197,
        ),
        (
            "export-settings",
            &saved[..],
            vec![
                "--debug",
                "0",
                "--export-settings",
                "out/a.json",
                "--slice",
                "1",
                "--export-settings",
                "out/b.json",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            0,
        ),
        (
            "export-slicedata",
            &saved[..],
            vec![
                "--debug",
                "0",
                "--export-slicedata",
                "out/a",
                "--slice",
                "1",
                "--export-slicedata",
                "out/b",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            0,
        ),
        (
            "export-3mf",
            &saved[..],
            vec![
                "--debug",
                "0",
                "--export-3mf",
                "a.3mf",
                "--export-3mf",
                "b.3mf",
                "saved.3mf",
            ],
            0,
        ),
        (
            "export-stl",
            &saved[..],
            vec!["--debug", "0", "--export-stl", "--export-stl", "saved.3mf"],
            0,
        ),
        (
            "export-stls",
            &saved[..],
            vec![
                "--debug",
                "0",
                "--export-stls",
                "sa",
                "--export-stls",
                "sb",
                "saved.3mf",
            ],
            0,
        ),
    ];
    for (name, fixture, args, exit) in cases {
        compare_case(
            &runner,
            name,
            fixture,
            &|cwd| {
                fs::create_dir_all(cwd.join("out/a")).unwrap();
                fs::create_dir_all(cwd.join("out/b")).unwrap();
            },
            (&args, exit),
        );
    }
}

#[test]
fn repeated_non_action_options_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (_, saved) = save_mk4(&runner);
    compare_case(
        &runner,
        "repeat-outputdir",
        &saved,
        &|cwd| {
            fs::create_dir_all(cwd.join("out1")).unwrap();
            fs::create_dir_all(cwd.join("out2")).unwrap();
        },
        (
            &[
                "--debug",
                "0",
                "--slice",
                "1",
                "--outputdir",
                "out1",
                "--outputdir",
                "out2",
                "saved.3mf",
            ],
            0,
        ),
    );
    compare_case(
        &runner,
        "repeat-arrange",
        &saved,
        &|_| {},
        (
            &[
                "--debug",
                "0",
                "--arrange",
                "0",
                "--arrange",
                "1",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            0,
        ),
    );
    for (name, args) in [
        (
            "repeat-layer-height",
            vec![
                "--debug",
                "0",
                "--layer-height",
                "0.2",
                "--layer-height",
                "0.3",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
        ),
        (
            "repeat-load-settings",
            vec![
                "--debug",
                "0",
                "--load-settings",
                "machine.json",
                "--load-settings",
                "process.json",
                "--load-filaments",
                "filament.json",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "first.stl",
            ],
        ),
        (
            "repeat-nozzle-temperature",
            vec![
                "--debug",
                "0",
                "--nozzle-temperature",
                "200",
                "--nozzle-temperature",
                "210",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
        ),
    ] {
        if name == "repeat-load-settings" {
            let root = case_root(name);
            for side in ["native", "ares"] {
                copy_stl_fixture(&root.join(side));
            }
            let native = run_side(runner.bin(), &root.join("native"), &args, &|_| {});
            let ares = run_side(ares_bin(), &root.join("ares"), &args, &|_| {});
            assert_eq!(ares.code, native.code, "{name}: {root:?}");
            assert_eq!(ares.stderr, native.stderr, "{name}: {root:?}");
            compare_files(&native.files, &ares.files, &root);
        } else {
            compare_case(&runner, name, &saved, &|_| {}, (&args, 0));
        }
    }
}
