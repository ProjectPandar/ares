use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use crate::runner::OrcaRunner;

#[test]
fn a1_timelapse_toolchange_keeps_the_layer_z() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-a1-timelapse-toolchange-");
    let input = root.join("a1-timelapse-toolchange.3mf");
    fs::write(
        &input,
        include_bytes!("../../../../../tests/parity/sweep-parity/a1-timelapse-toolchange.3mf"),
    )
    .unwrap();
    let argv = [
        "--slice",
        "0",
        "--outputdir",
        "out",
        input.to_str().unwrap(),
    ]
    .map(OsString::from);
    let (native, _) = compare_slice(&runner, &root, &argv);
    let gcode = fs::read_to_string(root.join("native/cwd/out/plate_1.gcode")).unwrap();
    assert!(gcode.contains("\nG1 Z.4\n"), "{root:?}");
    assert!(!gcode.contains("\nG1 Z0\n"), "{root:?}");
    assert_eq!(native.status.code(), Some(0), "{root:?}");
}
