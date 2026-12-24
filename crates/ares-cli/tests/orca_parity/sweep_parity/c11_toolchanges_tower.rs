use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use crate::runner::OrcaRunner;

#[test]
fn c11_total_toolchanges_comes_from_wipe_tower() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-c11-toolchanges-tower-");
    let input = root.join("small-layer-uniform.3mf");
    fs::write(
        &input,
        include_bytes!("../../../../../tests/parity/sequential-fan-mover/small-layer-uniform.3mf"),
    )
    .unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--enable-prime-tower=1".into(),
        input.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(&runner, &root, &argv);
}
