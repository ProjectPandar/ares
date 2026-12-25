use super::{compare_slice, temp_root};

use std::ffi::OsString;

use crate::runner::{OrcaRunner, repo_root};

#[test]
fn raft_subtracts_raft_layers_from_infill_layer_index() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("raft-infill-layer-parity-");
    let model =
        repo_root().join("tests/parity/validation/kobra3-centered/0.4-outer-only-two-objects.3mf");
    let argv: Vec<OsString> = vec![
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--raft-layers=1".into(),
        model.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}
