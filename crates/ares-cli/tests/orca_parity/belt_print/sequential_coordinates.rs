use std::fs;

use crate::{OrcaRunner, golden, runner::stages};

const ONE_SLOT: &[u8] = include_bytes!(
    "../../../../../tests/parity/belt-placement/ir3-v2-two-part-copies-by-object-one-slot.3mf"
);
const SLOT1: &[u8] = include_bytes!(
    "../../../../../tests/parity/belt-placement/ir3-v2-two-part-copies-by-object-slot1.3mf"
);
const SLOT2: &[u8] = include_bytes!(
    "../../../../../tests/parity/belt-placement/ir3-v2-two-part-copies-by-object-slot2.3mf"
);
const BY_OBJECT: &[u8] = include_bytes!("../../../../../tests/parity/belt-placement/by-object.3mf");

#[test]
fn arranged_sequential_belt_copies_keep_their_own_layer_z() {
    for (label, input) in [
        ("arranged-one-slot", ONE_SLOT),
        ("arranged-slot1", SLOT1),
        ("arranged-slot2", SLOT2),
    ] {
        compare_cli(label, input, &["--slice", "0", "--arrange=1"]);
    }
}

#[test]
fn unarranged_sequential_belt_copies_keep_their_own_layer_z() {
    compare_cli("unarranged-one-slot", ONE_SLOT, &["--slice", "0"]);
}

#[test]
fn repeated_sequential_belt_copies_keep_their_own_layer_z() {
    compare_cli(
        "repeated-one-slot",
        ONE_SLOT,
        &["--slice", "1", "--repetitions", "2"],
    );
    compare_cli(
        "repeated-by-object",
        BY_OBJECT,
        &["--slice", "1", "--repetitions", "2"],
    );
}

fn compare_cli(label: &str, input: &[u8], options: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "belt sequential copy layer coordinates require Native OrcaSlicer",
        );
        return;
    };
    let work = runner.work_dir().join(label);
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), input).unwrap();
    let args = std::iter::once("--slice".to_owned())
        .chain(std::iter::once(options[1].to_owned()))
        .chain(std::iter::once("--outputdir".to_owned()))
        .chain(std::iter::once("out".to_owned()))
        .chain(options[2..].iter().map(|option| (*option).to_owned()))
        .chain(std::iter::once("input.3mf".to_owned()))
        .collect::<Vec<_>>();
    stages::run(runner.bin(), args.clone(), stages::Stage::Slice, &work).unwrap();
    fs::rename(&out, work.join("native")).unwrap();
    let native = fs::read(work.join("native/plate_1.gcode")).unwrap();
    fs::create_dir(&out).unwrap();
    let borrowed = args.iter().map(String::as_str).collect::<Vec<_>>();
    let ares = super::run_ares_with_args(&work, &borrowed);
    assert!(
        ares.status.success(),
        "Ares exited {} in {work:?}",
        ares.status
    );
    let actual = fs::read(out.join("plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&native, &actual)
        .unwrap_or_else(|error| panic!("{error}; {work:?}"));
}
