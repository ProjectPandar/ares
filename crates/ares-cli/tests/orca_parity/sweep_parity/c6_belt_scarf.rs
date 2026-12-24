use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use crate::runner::OrcaRunner;

#[test]
fn c6_belt_printer_omits_scarf_seam_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-c6-belt-scarf-");
    let input = root.join("belt.3mf");
    fs::write(
        &input,
        include_bytes!(
            "../../../../../tests/parity/belt-brim-fallback/auto-brim-on-first-plate.3mf"
        ),
    )
    .unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--seam-slope-type".into(),
        "all".into(),
        input.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(&runner, &root, &argv);
}
