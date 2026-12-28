use crate::runner::native_command::Command;
use std::fs;

use super::super::direct_stl_slice::{inventory, normalized_report};
use super::{OrcaRunner, artifacts, json, normalized_gcode, presets, square_stl, success};

#[test]
fn ordinary_arrange_accepts_rotations() {
    compare(
        "rotation",
        &["--allow-rotations"],
        Some("\"allow_rotations\":1"),
    );
}

#[test]
fn ordinary_arrange_accepts_multicolor_policy() {
    compare(
        "multicolor",
        &["--allow-multicolor-oneplate=0"],
        Some("\"allow_multi_materials_on_same_plate\":0"),
    );
}

#[test]
fn ordinary_arrange_overrides_y_alignment() {
    compare("alignment", &["--align-to-y-axis=OFF"], None);
}

fn compare(case: &str, modifier: &[&str], parameter: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("ordinary-assembly-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let (settings, filament) = presets(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    if case == "rotation" {
        let (machine, _) = settings.split_once(';').unwrap();
        let mut config: serde_json::Value =
            serde_json::from_slice(&fs::read(machine).unwrap()).unwrap();
        config["printable_area"] = json!(["0x0", "42x0", "42x100", "0x100"]);
        config["printer_structure"] = json!("corexy");
        fs::write(machine, config.to_string()).unwrap();
    }
    fs::write(root.join("small.stl"), square_stl([40.0, 45.0], 8.0, 2.0)).unwrap();
    fs::write(root.join("large.stl"), square_stl([68.0, 45.0], 12.0, 3.0)).unwrap();
    let args = [
        "--assemble",
        "--arrange",
        "1",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filament,
        "small.stl",
        "large.stl",
    ];
    let run = |command: &mut Command, dir: &str, flags: &[&str]| {
        fs::create_dir(root.join(dir)).unwrap();
        command
            .current_dir(&root)
            .args(["--slice", "0", "--outputdir", dir])
            .args(args)
            .args(flags);
        let output = super::run_maybe_native(command, &root, dir);
        fs::write(root.join(format!("{dir}.stdout")), &output.stdout).unwrap();
        fs::write(root.join(format!("{dir}.stderr")), &output.stderr).unwrap();
        success(output, &root);
    };
    run(
        Command::new(runner.bin()).args(["--debug", "5"]),
        "native",
        modifier,
    );
    let expected = normalized_gcode(&root.join("native/plate_1.gcode"));
    if let Some(parameter) = parameter {
        let diagnostic = fs::read_to_string(root.join("00000.log")).unwrap();
        assert!(
            diagnostic
                .lines()
                .any(|line| line.contains("Arrange full params:") && line.contains(parameter)),
            "{root:?}"
        );
    } else {
        run(&mut Command::new(runner.bin()), "aligned", &[]);
        assert!(
            normalized_gcode(&root.join("aligned/plate_1.gcode")) != expected,
            "Native alignment witness did not change at {root:?}"
        );
    }
    run(
        Command::new(env!("CARGO_BIN_EXE_ares")).arg("slice"),
        "ares",
        modifier,
    );
    let [native, ares] = [root.join("native"), root.join("ares")];
    for dir in [&native, &ares] {
        assert_eq!(inventory(dir), ["plate_1.gcode", "result.json"], "{dir:?}");
        assert_eq!(normalized_report(dir)["return_code"], json!(0), "{dir:?}");
    }
    assert_eq!(
        normalized_report(&ares),
        normalized_report(&native),
        "{root:?}"
    );
    assert!(
        normalized_gcode(&ares.join("plate_1.gcode")) == expected,
        "G-code differs at {root:?}"
    );
}
