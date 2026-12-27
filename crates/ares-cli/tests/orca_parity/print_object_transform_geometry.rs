//! `PrintObject.cpp:145-160` centers each mirror-copy print object using
//! `Geometry.cpp:432-454,471-479`: a negative linear determinant flips one
//! axis column and selects the max-trace proper rotation (lowest axis on ties).

use std::fs;
use std::path::Path;

use crate::{
    artifacts,
    case_support::{cli_inventory, invoke_cli},
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

macro_rules! case {
    ($name:ident, $label:literal) => {
        #[test]
        fn $name() {
            compare(
                $label,
                include_bytes!(concat!(
                    "../../../../tests/parity/print-object-centering/",
                    $label,
                    ".3mf"
                )),
            );
        }
    };
}

case!(
    transform_center_mirror_after_identity,
    "transform-center-mirror-after-identity"
);
case!(
    transform_center_mirror_before_identity,
    "transform-center-mirror-before-identity"
);
case!(transform_center_mirror_y, "transform-center-mirror-y");
case!(
    transform_center_mirror_x_rot90,
    "transform-center-mirror-x-rot90"
);
case!(
    transform_center_mirror_x_rot30,
    "transform-center-mirror-x-rot30"
);
case!(
    transform_center_tilt_x_and_mirror,
    "transform-center-tilt-x-and-mirror"
);

fn compare(label: &str, input: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("print-object-transform-geometry-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let repo = crate::runner::repo_root();
    let arachne = repo.join("tests/parity/arachne");
    let load_settings = format!(
        "{};{}",
        arachne.join("machine.json").display(),
        arachne.join("process.json").display()
    );
    let load_filaments = arachne.join("filament.json").display().to_string();
    let argv = [
        "--load-settings",
        load_settings.as_str(),
        "--load-filaments",
        load_filaments.as_str(),
        "--slice",
        "0",
        "--outputdir",
        "out",
        "input.3mf",
    ];
    let run = |bin: &Path, engine: &str| -> std::path::PathBuf {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), input).unwrap();
        let _ = invoke_cli(bin, &cwd, &argv);
        cwd
    };
    let native_cwd = run(runner.bin(), "native");
    let ares_cwd = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(
        fs::read(root.join("ares/exit")).unwrap(),
        fs::read(root.join("native/exit")).unwrap(),
        "exit code differs ({label}): {root:?}"
    );
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("native").join(channel)).unwrap(),
            fs::read(root.join("ares").join(channel)).unwrap(),
            "{channel} differs ({label}): {root:?}"
        );
    }
    assert_eq!(
        cli_inventory(&ares_cwd),
        cli_inventory(&native_cwd),
        "inventory differs ({label}): {root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_cwd.join("out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_cwd.join("out/result.json")).unwrap()),
        "result.json differs ({label}): {root:?}"
    );
    let native = fs::read(native_cwd.join("out/plate_1.gcode")).unwrap();
    let ares = fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap();
    compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|error| panic!("whole G-code differs ({label}): {error}: {root:?}"));
}
