use crate::{
    artifacts,
    case_support::cli_compatible_expression_group::stage_installed_cli,
    golden,
    runner::{
        OrcaRunner,
        stages::{self, Stage},
    },
};
use std::{fs, process::Command};

#[test]
fn h2c_routes_around_the_tower_from_the_script_position() {
    compare(
        "h2c-tower-detour-",
        include_bytes!("../../../../tests/parity/h2c-tower-return/detour.3mf"),
        true,
    );
}

#[test]
fn h2c_returns_directly_to_wipe_when_avoidance_is_disabled() {
    compare(
        "h2c-tower-direct-",
        include_bytes!("../../../../tests/parity/h2c-tower-return/direct.3mf"),
        false,
    );
}

fn compare(prefix: &str, project: &[u8], detour: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    fs::write(root.join("input.3mf"), project).unwrap();
    fs::create_dir(root.join("native")).unwrap();
    let args = ["--slice", "1", "--outputdir", "native", "input.3mf"];
    stages::run(runner.bin(), args.map(str::to_owned), Stage::Slice, &root)
        .unwrap_or_else(|error| panic!("{error}; {root:?}"));
    let reference = fs::read_to_string(root.join("native/plate_1.gcode")).unwrap();
    assert!(reference.contains("; filament_map = 1,2\n"));
    assert!(reference.lines().any(|line| line == "T0"));
    assert!(reference.lines().any(|line| line == "T1"));
    let (_, after_script) = reference.split_once("\nG1 X250 Y265 F12000\n").unwrap();
    let (approach, _) = after_script.split_once("; CP_TOOLCHANGE_WIPE ").unwrap();
    let moves = approach
        .lines()
        .filter(|line| line.starts_with("G1 X"))
        .count();
    if detour {
        assert!(moves > 1, "expected tower detour; {root:?}");
    } else {
        assert_eq!(
            moves, 1,
            "expected direct return to the wipe entry; {root:?}"
        );
    }

    fs::create_dir(root.join("ares")).unwrap();
    let result = Command::new(stage_installed_cli(&root))
        .current_dir(&root)
        .args(["--slice", "1", "--outputdir", "ares", "input.3mf"])
        .output()
        .unwrap();
    fs::write(root.join("ares.stdout"), &result.stdout).unwrap();
    fs::write(root.join("ares.stderr"), &result.stderr).unwrap();
    assert!(
        result.status.success(),
        "Ares {:?}; {root:?}",
        result.status
    );
    let actual = fs::read(root.join("ares/plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(reference.as_bytes(), &actual)
        .unwrap_or_else(|error| panic!("{error}; {root:?}"));
}
