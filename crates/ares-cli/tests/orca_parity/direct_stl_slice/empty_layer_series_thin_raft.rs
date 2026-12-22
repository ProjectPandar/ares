use std::fs;

use super::{OrcaRunner, square_stl, stock::*};

const MISSING_LAYERS: &str = "No layers were detected. You might want to repair the model or check its size or thickness and retry.\n\n";

#[test]
fn thin_object_with_raft_reaches_missing_layers_error() {
    for (raft_layers, precise_z_height) in [("0", false), ("0", true), ("2", false), ("2", true)] {
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            return;
        };
        let model = runner.work_dir().join("thin.stl");
        fs::write(&model, square_stl([108.0, 122.0], 20.0, 0.002)).unwrap();
        let model = model.to_str().unwrap();
        let mut options = vec![
            "--raft-layers",
            raft_layers,
            "--layer-height",
            "0.2",
            "--initial-layer-print-height",
            "0.2",
            "--min-layer-height",
            "0.07",
        ];
        if precise_z_height {
            options.push("--precise-z-height");
        }
        let argv = slice_args(ENDER_3, &[model], &options);
        let native = compare_refusal(&runner, &argv, -100);
        assert_eq!(
            native.stderr,
            MISSING_LAYERS.as_bytes(),
            "raft_layers={raft_layers} precise_z_height={precise_z_height} at {:?}",
            runner.work_dir()
        );
    }
}
