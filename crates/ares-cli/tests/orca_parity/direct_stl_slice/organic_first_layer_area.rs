//! `Print.cpp:4443-4465`: only `stInnerTree` support layers add their slice
//! contours to the first-layer print area. Organic support layers are
//! `stInnerNormal` and add the area their fills cover.

use std::{fs, path::Path};

use super::{OrcaRunner, stock::*};
use crate::{case_support::cli_no_check::run, golden, load_settings_cli::banner_normalized};

fn compare(model: &str, options: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let mut args = vec!["--support-type", "tree(auto)", "--support-style", "organic"];
    args.extend(options);
    let argv = slice_args(MK4, &[model], &args);
    let [native, ares] = [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ]
    .map(|(engine, bin)| {
        let output = run(bin, root, engine, &argv);
        assert_eq!(output.status.code(), Some(0), "{root:?} {output:?}");
        banner_normalized(&fs::read(root.join(engine).join("cwd/out/plate_1.gcode")).unwrap())
    });
    if let Some(difference) = golden::first_difference(&native, &ares) {
        panic!("{difference}\n{root:?}");
    }
}

#[test]
fn organic_raft_without_support_matches_native() {
    compare("cube10.stl", &["--raft-layers", "1"]);
}

#[test]
fn organic_support_matches_native() {
    compare(
        "normal-support-entry-route/cantilever.stl",
        &["--enable-support"],
    );
}

#[test]
fn organic_support_on_raft_matches_native() {
    compare(
        "normal-support-entry-route/cantilever.stl",
        &["--enable-support", "--raft-layers", "2"],
    );
}
