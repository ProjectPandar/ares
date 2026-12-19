use std::{fs, path::Path, process::Command};

use super::{OrcaRunner, inventory, normalized_gcode, normalized_report};

macro_rules! preheating_cases {
    ($($case:ident: $($model:literal),+;)+) => {$(
        #[test]
        fn $case() {
            compare(&[$($model),+]);
        }
    )+};
}

preheating_cases! {
    narrow_neck: "arachne/neck.stl";
    wide_walls: "arachne/wide.stl";
    flipped_cube: "cli-info/cube10-flipped.stl";
    counterbore_split: "counterbore-n-split/n-split.stl";
    bridged_first_layer: "counterbore-partiallybridge/first-layer-hole.stl";
    straight_hole: "counterbore-partiallybridge/straight-hole.stl";
    small_cube: "cube08.stl";
    cube: "cube10.stl";
    inch_block: "export-stl-arranged-convert-unit/inch.stl";
    bridge_anchor: "grid-bridge-anchor-direction/plate.stl";
    honeycomb: "honeycomb-multiline/honeycomb-multiline-target.stl";
    prism: "multiline-union/prism.stl";
    slotted_prism: "multiline-union/rotated-slotted-prism.stl";
    overhang: "overhang.stl";
    contradictory_winding: "stl-closed-import-repair/contradiction-rollback.stl";
    disconnected_inward: "stl-closed-import-repair/disconnected-inward.stl";
    disconnected_zero: "stl-closed-import-repair/disconnected-zero.stl";
    adjacent_epsilon: "stl-closed-import-repair/epsilon-adjacent-below.stl";
    below_epsilon: "stl-closed-import-repair/epsilon-below.stl";
    high_valence: "stl-closed-import-repair/excluded-high-valence.stl";
    float_volume: "stl-closed-import-repair/float-volume.stl";
    inward_ascii: "stl-closed-import-repair/inward-ascii.stl";
    outward_binary: "stl-closed-import-repair/outward-binary.stl";
    sliced_inward: "stl-closed-import-repair/slice-inward-ascii.stl";
    sliced_outward: "stl-closed-import-repair/slice-outward-ascii.stl";
    authored_normals: "stl-closed-import-repair/wrong-authored-binary.stl";
    clean_corners: "stl-exact-repeated-corners/clean.stl";
    repeated_corners: "stl-exact-repeated-corners/repeat-chain.stl";
    fresh_orientation: "stl-export-orient/fresh.stl";
    large_cube: "stock-rectilinear/cube20.stl";
    supported_bridge: "support-blocker-sliced/bridge.stl";
    holed_prism: "tri-hexagon-multiline/holed-prism.stl";
    unequal_ends: "unequal-end-prism.stl";
    two_cubes: "cube10.stl", "stock-rectilinear/cube20.stl";
    notched_and_neck: "direct-stl-allow-rotations/notched-90.stl", "arachne/neck.stl";
}

fn compare(models: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let repo = crate::runner::repo_root();
    let profiles = repo.join("OrcaSlicer/resources/profiles/BBL");
    let machine = profiles.join("machine/Bambu Lab H2D 0.4 nozzle.json");
    let process = profiles.join("process/0.20mm Standard @BBL H2D.json");
    let filament = profiles.join("filament/Bambu PLA Basic @BBL H2D.json");
    let mut args = vec![
        "--load-settings".to_owned(),
        format!("{};{}", machine.display(), process.display()),
        "--load-filaments".to_owned(),
        filament.display().to_string(),
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ];
    let fixtures = repo.join("tests/parity");
    args.extend(
        models
            .iter()
            .map(|m| fixtures.join(m).display().to_string()),
    );
    fs::write(root.join("argv.txt"), args.join("\n")).unwrap();
    let native = root.join("native");
    let ares = root.join("ares");
    run(&native, runner.bin(), &args);
    run(&ares, Path::new(env!("CARGO_BIN_EXE_ares")), &args);
    let native = native.join("out");
    let ares = ares.join("out");
    assert_eq!(
        normalized_report(&native),
        normalized_report(&ares),
        "{root:?}"
    );
    let expected = normalized_gcode(&native.join("plate_1.gcode"));
    for marker in ["; MACHINE_START_GCODE_END", "; MACHINE_END_GCODE_START"] {
        assert!(
            expected
                .split(|&b| b == b'\n')
                .any(|line| line == marker.as_bytes()),
            "missing {marker} at {root:?}"
        );
    }
    assert!(
        normalized_gcode(&ares.join("plate_1.gcode")) == expected,
        "whole G-code differs at {root:?}"
    );
}

fn run(cwd: &Path, bin: &Path, args: &[String]) {
    let dir = cwd.join("out");
    let tmp = cwd.join("tmp");
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir(&tmp).unwrap();
    let mut command = Command::new(bin);
    command
        .args(args)
        .current_dir(cwd)
        .env("TMPDIR", tmp)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    let result = if crate::runner::native_command::is_native(bin) {
        crate::runner::native_command::run(&mut command, &cwd.with_extension("capture"))
    } else {
        command.output().unwrap()
    };
    fs::write(cwd.join("stderr.log"), &result.stderr).unwrap();
    fs::write(cwd.join("stdout.log"), &result.stdout).unwrap();
    fs::write(cwd.join("exit"), result.status.code().unwrap().to_string()).unwrap();
    assert!(result.status.success(), "{cwd:?}");
    assert_eq!(inventory(&dir), ["plate_1.gcode", "result.json"]);
    assert_eq!(normalized_report(&dir)["return_code"], 0);
}
