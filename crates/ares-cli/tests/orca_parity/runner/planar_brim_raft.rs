use ares_core::GenerationMetadata;

use super::{OrcaRunner, native_api_cli::NativeCase};

const RAFT_OUTER: &[u8] =
    include_bytes!("../../../../../tests/parity/planar-brim-raft/raft-outer-brim.3mf");
const RAFT_NO_BRIM: &[u8] =
    include_bytes!("../../../../../tests/parity/planar-brim-raft/raft-no-brim.3mf");
const NO_RAFT_OUTER: &[u8] =
    include_bytes!("../../../../../tests/parity/planar-brim-raft/no-raft-outer-brim.3mf");
const MIXED: &[u8] =
    include_bytes!("../../../../../tests/parity/planar-brim-raft/mixed-first-raft.3mf");

fn compare(project: &[u8], prefix: &str, has_raft: bool, expected_brim_zs: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = NativeCase::slice_live(&runner, project, prefix);
    assert_eq!(
        native.native.contains(";TYPE:Support interface\n"),
        has_raft
    );
    let mut z = "";
    let mut brim_zs = Vec::new();
    for line in native.native.lines() {
        if let Some(layer_z) = line.strip_prefix(";Z:") {
            z = layer_z;
        } else if line == ";TYPE:Brim" {
            brim_zs.push(z);
        }
    }
    assert_eq!(brim_zs, expected_brim_zs);
    native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn outer_brim_does_not_print_above_a_raft() {
    compare(RAFT_OUTER, "planar-brim-raft-outer-", true, &[]);
}

#[test]
fn raft_with_no_brim_matches_native() {
    compare(RAFT_NO_BRIM, "planar-brim-raft-no-brim-", true, &[]);
}

#[test]
fn outer_brim_without_a_raft_prints_at_bed_level() {
    compare(NO_RAFT_OUTER, "planar-brim-no-raft-outer-", false, &["0.2"]);
}

#[test]
fn mixed_plate_keeps_the_raft_free_objects_brim() {
    compare(MIXED, "planar-brim-raft-mixed-", true, &["0.2"]);
}
