use std::{fs, path::Path};

use crate::{
    case_support::cli_cases::cli_slicedata_load::case_root, case_support::fifo_case,
    runner::OrcaRunner,
};

use super::support::{ares_bin, compare_case, compare_files, copy_fixture, run_side, save_mk4};

#[test]
fn pre_loop_options_and_conflicts_behind_slice_keep_global_meaning() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (root, saved) = save_mk4(&runner);
    let global = [
        "--debug",
        "0",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--uptodate",
        "--min-save",
        "--load-defaultfila",
        "--normative-check=0",
        "--strict",
        "saved.3mf",
    ];
    let native = run_side(runner.bin(), &root.join("global-native"), &global, &|cwd| {
        copy_fixture(cwd, &saved)
    });
    let ares = run_side(ares_bin(), &root.join("global-ares"), &global, &|cwd| {
        copy_fixture(cwd, &saved)
    });
    assert_eq!(native.code, Some(0), "global: {root:?}");
    assert_eq!(ares.code, native.code, "global: {root:?}");
    assert_eq!(ares.stderr, native.stderr, "global: {root:?}");
    assert_eq!(ares.stdout, native.stdout, "global: {root:?}");
    compare_files(&native.files, &ares.files, &root);
    for (name, extra) in [
        ("inspect-mesh", vec!["--inspect-mesh"]),
        ("inspect-paint", vec!["--inspect-paint"]),
        ("export-settings-stdout", vec!["--export-settings", "-"]),
    ] {
        let mut args = vec!["--debug", "0", "--slice", "1", "--outputdir", "out"];
        args.extend(extra);
        args.push("saved.3mf");
        compare_case(
            &runner,
            &format!("conflict-{name}"),
            &saved,
            &|_| {},
            (&args, 254),
        );
    }
    let pipe_root = case_root("pipe-behind-slice");
    let project = pipe_root.join("saved.3mf");
    fs::write(&project, &saved).unwrap();
    for (side, bin) in [("native", runner.bin().as_path()), ("ares", ares_bin())] {
        let cwd = pipe_root.join(format!("{side}-pipe"));
        let records = fifo_case::run(
            bin,
            &cwd,
            &project,
            &["--debug", "0", "--slice", "1", "--outputdir", "out"],
            (true, 0),
        );
        assert!(!records.is_empty(), "pipe records at {cwd:?}");
    }
    let out_files = |dir: &Path| -> std::collections::BTreeMap<String, Vec<u8>> {
        let mut files = std::collections::BTreeMap::new();
        for entry in fs::read_dir(dir.join("out")).unwrap() {
            let path = entry.unwrap().path();
            if path.is_file() && !path.extension().is_some_and(|ext| ext == "log") {
                files.insert(
                    path.file_name().unwrap().to_string_lossy().into_owned(),
                    fs::read(&path).unwrap(),
                );
            }
        }
        files
    };
    compare_files(
        &out_files(&pipe_root.join("native-pipe")),
        &out_files(&pipe_root.join("ares-pipe")),
        &pipe_root,
    );
}
