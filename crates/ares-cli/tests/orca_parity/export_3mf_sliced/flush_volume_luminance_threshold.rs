use std::{fs, path::Path};

use serde_json::Value;

use super::super::{invoke, read_members};
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn flush_volumes_matrix_uses_unnormalized_u8_luminance_threshold() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = repo_root().join(
        "tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_h2c_thirteen_defined_xy.3mf",
    );
    let root = runner.work_dir().join("flush-lum");
    let argv = [
        "--slice",
        "0",
        "--export-3mf",
        "out.3mf",
        input.to_str().unwrap(),
    ];
    let run = |bin: &Path, engine: &str| {
        let cwd = root.join(engine).join("run");
        fs::create_dir_all(&cwd).unwrap();
        assert_eq!(
            invoke(bin, &cwd, &argv),
            Some(0),
            "{engine} export failed in {}",
            cwd.display()
        );
        let members = read_members(&cwd.join("out.3mf"));
        let settings: Value = serde_json::from_slice(
            &members
                .iter()
                .find(|entry| entry.name == "Metadata/project_settings.config")
                .expect("Metadata/project_settings.config present")
                .bytes,
        )
        .unwrap();
        let gcode = std::str::from_utf8(
            &members
                .iter()
                .find(|entry| entry.name == "Metadata/plate_1.gcode")
                .expect("Metadata/plate_1.gcode present")
                .bytes,
        )
        .unwrap()
        .lines()
        .find(|line| line.starts_with("; flush_volumes_matrix = "))
        .expect("gcode flush_volumes_matrix config line present")
        .to_owned();
        (settings["flush_volumes_matrix"].clone(), gcode)
    };
    let (native_matrix, native_gcode) = run(runner.bin(), "native");
    let (ares_matrix, ares_gcode) = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(
        ares_matrix, native_matrix,
        "Metadata/project_settings.config flush_volumes_matrix"
    );
    assert_eq!(
        ares_gcode, native_gcode,
        "Metadata/plate_1.gcode flush_volumes_matrix"
    );
}
