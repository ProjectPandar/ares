//! OrcaSlicer 2.5.0 `FillCrossHatch.cpp:211–222` rounds translated
//! transition lines before multiline expansion and clipping.

use std::{fs, path::PathBuf, process::Command};

use crate::{
    OrcaRunner, artifacts,
    golden::compare_ordered_bytes_generator_only,
    runner::{
        native_api_cli::{NativeCase, sha},
        stages::{self, Stage},
    },
};

macro_rules! witness {
    ($name:ident, $factor:literal $(, $option:literal)*) => {
        mod $name {
            const FLAGS: &[&str] = &[$($option,)* "--sparse-infill-smooth-factor", $factor];

            #[test]
            fn resaved() {
                super::compare_resaved(stringify!($name), FLAGS);
            }

            #[test]
            fn direct() {
                super::compare_direct(stringify!($name), FLAGS);
            }
        }
    };
}

witness!(low, "10%");
witness!(half, "50%");
witness!(maximum, "100%");
witness!(multiline, "50%", "--fill-multiline", "2");
witness!(coarse_resolution, "50%", "--resolution", "0.04");
witness!(
    separated_multiline,
    "50%",
    "--separated-infills=1",
    "--fill-multiline",
    "2"
);

fn native_save(runner: &OrcaRunner, label: &str) -> PathBuf {
    let stock = include_bytes!("../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");
    assert_eq!(
        sha(stock),
        "6f46e288bcfca5a18be1e44fab089ac2cbac70542c6ee173ad5492bc19084814"
    );
    let root = tempfile::Builder::new()
        .prefix(&format!("crosshatch-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    fs::write(root.join("stock.3mf"), stock).unwrap();
    stages::run_live(
        runner.bin(),
        ["--export-3mf", "saved.3mf", "stock.3mf"].map(str::to_owned),
        Stage::Export,
        &root,
    )
    .unwrap();
    root
}

fn compare_resaved(label: &str, flags: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = native_save(&runner, &format!("resave-{label}"));
    let args = ["--export-3mf", "override.3mf"]
        .into_iter()
        .chain(flags.iter().copied())
        .chain(["saved.3mf"]);
    stages::run_live(runner.bin(), args.map(str::to_owned), Stage::Export, &root).unwrap();
    let project = fs::read(root.join("override.3mf")).unwrap();
    let case = NativeCase::slice_live_with_selector(
        &runner,
        &project,
        &format!("crosshatch-slice-{label}-"),
        "1",
    );
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 12, 16, 0, 0, 0,
    ));
}

fn compare_direct(label: &str, flags: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = native_save(&runner, &format!("direct-{label}"));
    let args = ["--slice", "1", "--outputdir", "native"]
        .into_iter()
        .chain(flags.iter().copied())
        .chain(["saved.3mf"]);
    stages::run_live(runner.bin(), args.map(str::to_owned), Stage::Slice, &root).unwrap();
    let cli = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&root)
        .args(["--slice", "1", "--outputdir", "ares"])
        .args(flags)
        .arg("saved.3mf")
        .output()
        .unwrap();
    fs::write(root.join("ares.cli.stdout"), &cli.stdout).unwrap();
    fs::write(root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert!(cli.status.success(), "Ares {root:?}: {cli:?}");
    compare_ordered_bytes_generator_only(
        &fs::read(root.join("native/plate_1.gcode")).unwrap(),
        &fs::read(root.join("ares/plate_1.gcode")).unwrap(),
    )
    .unwrap_or_else(|error| panic!("{root:?}: {error}"));
}
