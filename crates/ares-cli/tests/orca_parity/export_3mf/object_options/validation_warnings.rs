//! The `got warnings` log lines of `Print::validate` (`OrcaSlicer.cpp:7043-7046`).
use std::fs;

use serde_json::json;

use super::super::super::OrcaRunner;
use super::support::{compare, presets};
use super::{Inputs, PRESETS};

#[test]
fn sliced_exports_log_validation_warnings_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut inputs = Inputs::new(&runner);
    inputs.presets = presets(
        runner.work_dir(),
        "warning",
        &json!({}),
        &json!({"precise_outer_wall": "1", "wall_sequence": "outer wall/inner wall"}),
    );
    for names in ["a", "a b", "obj", "plain"] {
        for slice in ["0", "1"] {
            let case = format!("{names}-warnings-{slice}").replace(' ', "_");
            let argv: Vec<&str> = inputs.presets[..PRESETS]
                .iter()
                .map(String::as_str)
                .chain(["--debug", "2", "--slice", slice, "--export-3mf", "x.3mf"])
                .collect();
            compare((&runner, &case), &argv, &inputs.files(names), 0);
            let [native, ares] = ["native", "ares"].map(|side| {
                let log = runner.work_dir().join("object-options").join(&case);
                let log = fs::read_to_string(log.join(side).join("00000.log")).unwrap();
                log.lines()
                    .filter_map(|line| Some(line[line.find("got warnings: ")?..].to_owned()))
                    .collect::<Vec<_>>()
            });
            assert!(!native.is_empty(), "Native logs no warning for {case}");
            assert_eq!(ares, native, "warnings of {case}");
        }
    }
}
