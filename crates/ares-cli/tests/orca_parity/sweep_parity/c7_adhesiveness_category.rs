use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use crate::runner::OrcaRunner;

#[test]
fn c7_short_adhesiveness_category_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-c7-adhesiveness-category-");
    let input = root.join("smooth.3mf");
    fs::write(
        &input,
        include_bytes!("../../../../../tests/parity/type1-finish-result-merge/smooth.3mf"),
    )
    .unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--filament-adhesiveness-category".into(),
        "300".into(),
        input.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(&runner, &root, &argv);
}
