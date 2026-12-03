use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn check(project: &[u8], name: &str, approach: &str, connector: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, name);
    let (before, wipe) = case
        .native
        .split_once("; CP_TOOLCHANGE_WIPE CT0 FL0\n")
        .unwrap();
    assert_eq!(
        before.lines().rev().find(|line| line.starts_with("G1 X")),
        Some(approach),
        "Native approach to the first later non-solid purge"
    );
    let (wipe, _) = wipe.split_once("; WIPE_TOWER_END\n").unwrap();
    assert_eq!(
        wipe.lines().find(|line| line.starts_with("G1  Y")),
        Some(connector),
        "Native first purge-row connector"
    );
    case.compare(GenerationMetadata::default());
}

#[test]
fn h2c_unaligned_gap_matches_native() {
    check(
        include_bytes!("../../../../tests/parity/type1-incoming-category-purge-gap/h2c-250.3mf"),
        "type1-purge-gap-h2c-250-",
        "G1 X229.376 Y238.955 F60000",
        "G1  Y237.080  E0.1603",
    );
}

#[test]
fn h2c_uses_the_aligned_incoming_gap() {
    check(
        include_bytes!("../../../../tests/parity/type1-incoming-category-purge-gap/h2c-300.3mf"),
        "type1-purge-gap-h2c-300-",
        "G1 X233.154 Y241.907 F60000",
        "G1  Y239.207  E0.2309",
    );
}

#[test]
fn h2d_uses_the_aligned_incoming_gap() {
    check(
        include_bytes!("../../../../tests/parity/type1-incoming-category-purge-gap/h2d-300.3mf"),
        "type1-purge-gap-h2d-300-",
        "G1 X135.999 Y243.557 F60000",
        "G1  Y241.557  E0.0760",
    );
}
