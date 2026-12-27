//! `AvoidCrossingPerimeters.cpp:1100,1122-1155,1340`: each PrintObject
//! builds its avoid-crossing boundary from its own transformed `Layer::lslices`
//! (`GCode.cpp:7631-7632,7865-7866`). Copies with another rotation/scale/mirror
//! are distinct print objects and must not share the first copy's outline.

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

case!(avoid_crossing_brim_groups, "brim-groups");
case!(avoid_crossing_fractional_shifts, "fractional-shifts");
case!(
    avoid_crossing_reversed_source_order,
    "reversed-source-order"
);
case!(avoid_crossing_rotation_exclusion, "rotation-exclusion");
case!(avoid_crossing_rotation_group, "rotation-group");
case!(avoid_crossing_rotation_thirty, "rotation-thirty");
case!(avoid_crossing_scale_group, "scale-group");
case!(avoid_crossing_skirt_groups, "skirt-groups");
case!(avoid_crossing_support_groups, "support-groups");
case!(avoid_crossing_z_shrink, "z-shrink");
case!(avoid_crossing_mirror_group, "mirror-group");
case!(avoid_crossing_nonprintable_first, "nonprintable-first");
case!(avoid_crossing_xy_copy_control, "xy-copy");
case!(avoid_crossing_single_control, "single");

fn compare(label: &str, input: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("avoid-crossing-print-object-{label}-"))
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
