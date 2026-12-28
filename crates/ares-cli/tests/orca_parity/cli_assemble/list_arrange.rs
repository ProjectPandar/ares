use super::super::direct_stl_slice::{inventory, normalized_report};
use super::list_overflow::compare_failure_reports;
use super::{
    OrcaRunner, artifacts, fixture, fs, json, normalized_gcode, presets, square_stl, success,
};
use crate::runner::native_command::Command;
use std::path::Path;

#[test]
fn cli_assemble_list_fixed_single_filament() {
    compare_list_placement(false, [60_000, 70_000]);
}

#[test]
fn cli_assemble_list_arranges_single_filament() {
    compare_list_placement(true, [110_000, 102_000]);
}

fn compare_list_placement(need_arrange: bool, small_center: [i32; 2]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(if need_arrange {
            "assembly-list-arranged-"
        } else {
            "assembly-list-fixed-"
        })
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let (settings, filament) = presets(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    fs::write(root.join("small.stl"), square_stl([-5.0, -5.0], 10.0, 1.0)).unwrap();
    fs::write(root.join("large.stl"), square_stl([-7.0, -7.0], 14.0, 8.0)).unwrap();
    fs::write(
        root.join("list.json"),
        json!({"plates":[{"plate_name":"layered", "need_arrange":need_arrange, "objects":[
            {"path":"small.stl","count":1,"filaments":[1],"pos_x":[60],"pos_y":[70]},
            {"path":"large.stl","count":1,"filaments":[1],"pos_x":[145],"pos_y":[125]}
        ]}]})
        .to_string(),
    )
    .unwrap();
    let shared = [
        "--load-assemble-list",
        "list.json",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filament,
    ];
    let run = |command: &mut Command, dir: &str| {
        command.current_dir(&root).args(shared);
        let result = super::run_maybe_native(command, &root, dir);
        fs::write(root.join(dir).join("stdout"), &result.stdout).unwrap();
        fs::write(root.join(dir).join("stderr"), &result.stderr).unwrap();
        fs::write(
            root.join(dir).join("exit"),
            format!("{:?}\n", result.status.code()),
        )
        .unwrap();
        success(result, &root);
    };
    for dir in ["native", "ares"] {
        fs::create_dir(root.join(dir)).unwrap();
    }
    run(
        Command::new(runner.bin()).args(["--slice", "1", "--debug", "5", "--outputdir", "native"]),
        "native",
    );
    let diagnostic = fs::read_to_string(root.join("00000.log")).unwrap();
    assert!(
        diagnostic.contains(&format!(
            "plate 1, need arrange {}, filaments_count 1",
            u8::from(need_arrange)
        )),
        "{root:?}"
    );
    if need_arrange {
        assert!(
            diagnostic.contains("finished plate 1's arranging"),
            "{root:?}"
        );
    }
    let native = root.join("native/plate_1.gcode");
    let walls = fixture::outer_wall_extents(&fs::read_to_string(&native).unwrap());
    assert_eq!(walls[0].len(), 2, "{root:?}");
    assert!(
        walls[0].iter().any(|[x0, y0, x1, y1]| {
            ((x0 + x1) / 2 - small_center[0]).abs() < 50
                && ((y0 + y1) / 2 - small_center[1]).abs() < 50
        }),
        "unexpected first-layer placement at {root:?}: {:?}",
        walls[0]
    );
    run(
        Command::new(env!("CARGO_BIN_EXE_ares")).args([
            "slice",
            "--plate",
            "1",
            "-o",
            "ares/plate_1.gcode",
        ]),
        "ares",
    );
    assert!(
        normalized_gcode(&root.join("ares/plate_1.gcode")) == normalized_gcode(&native),
        "G-code differs at {root:?}"
    );
}

#[test]
fn cli_assemble_list_keeps_mixed_filaments_fixed_with_tower_off() {
    compare_filaments("fixed", false, "by object", 2, None);
}

#[test]
fn cli_assemble_list_arranges_mixed_filaments_with_tower_off() {
    compare_filaments("arranged", true, "by object", 2, None);
}

#[test]
fn cli_assemble_list_arranges_mixed_filaments_by_layer_with_tower_off() {
    compare_filaments("layered", true, "by layer", 2, None);
}

#[test]
fn allows_same_filament_when_color_policy_is_omitted() {
    compare_filaments("same-default", true, "by layer", 1, None);
}

#[test]
fn explicitly_allows_mixed_filaments() {
    compare_filaments("allow", true, "by layer", 2, Some(true));
}

#[test]
fn reports_mixed_filament_arrangement_spill_when_disabled() {
    compare_filaments("spill", true, "by layer", 2, Some(false));
}

#[test]
fn packs_same_filament_when_mixing_is_disabled() {
    compare_filaments("same", true, "by layer", 1, Some(false));
}

#[test]
fn keeps_fixed_mixed_filaments_when_mixing_is_disabled() {
    compare_filaments("fixed-no-mix", false, "by object", 2, Some(false));
}

fn compare_filaments(
    case: &str,
    need_arrange: bool,
    print_sequence: &str,
    second_filament: u8,
    color_policy: Option<bool>,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("assembly-list-filaments-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let (settings, filaments) =
        stage_filament_list(&root, need_arrange, print_sequence, second_filament);
    let shared = [
        "--load-assemble-list",
        "list.json",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
    ];
    let flag = color_policy.map(|allow| {
        if allow {
            "--allow-multicolor-oneplate=1"
        } else {
            "--allow-multicolor-oneplate=0"
        }
    });
    let run = |command: &mut Command, dir: &str| {
        fs::create_dir(root.join(dir)).unwrap();
        command.current_dir(&root).args(shared).args(flag);
        let result = super::run_maybe_native(command, &root, dir);
        fs::write(root.join(format!("{dir}.stdout")), &result.stdout).unwrap();
        fs::write(root.join(format!("{dir}.stderr")), &result.stderr).unwrap();
        fs::write(
            root.join(format!("{dir}.exit")),
            format!("{:?}\n", result.status.code()),
        )
        .unwrap();
        result
    };
    let overflow = need_arrange && second_filament == 2 && color_policy == Some(false);
    let native = run(
        Command::new(runner.bin()).args(["--outputdir", "native", "--slice", "1", "--debug", "5"]),
        "native",
    );
    assert_eq!(
        native.status.code(),
        Some(if overflow { 235 } else { 0 }),
        "{root:?}: {native:?}"
    );
    assert_native_filament_arrangement(
        &root,
        need_arrange,
        print_sequence,
        second_filament,
        overflow,
    );
    let actual = run(
        Command::new(env!("CARGO_BIN_EXE_ares")).args([
            "slice",
            "--plate",
            "1",
            "-o",
            "ares/plate_1.gcode",
        ]),
        "ares",
    );
    assert_eq!(
        actual.status.code(),
        native.status.code(),
        "{root:?}: {actual:?}"
    );
    compare_filament_outputs(&root, overflow);
}

pub(super) fn stage_filament_list(
    root: &Path,
    need_arrange: bool,
    print_sequence: &str,
    second_filament: u8,
) -> (String, String) {
    let (settings, filament) = presets(root, "Creality", "Creality Ender-3 0.4 nozzle");
    let (machine, process) = settings.split_once(';').unwrap();
    let process_path = root.join("process-tower-off.json");
    let mut process_config: serde_json::Value =
        serde_json::from_slice(&fs::read(process).unwrap()).unwrap();
    process_config["enable_prime_tower"] = json!("0");
    process_config["print_sequence"] = json!(print_sequence);
    fs::write(
        &process_path,
        serde_json::to_vec_pretty(&process_config).unwrap(),
    )
    .unwrap();
    let settings = format!("{machine};{}", process_path.display());
    let filament_two = root.join("filament-1.json");
    fs::copy(&filament, &filament_two).unwrap();
    let filaments = format!("{filament};{}", filament_two.display());
    fs::write(root.join("small.stl"), square_stl([-5.0, -5.0], 10.0, 1.0)).unwrap();
    fs::write(root.join("large.stl"), square_stl([-7.0, -7.0], 14.0, 8.0)).unwrap();
    fs::write(
        root.join("list.json"),
        json!({"plates":[{"plate_name":"mixed", "need_arrange":need_arrange, "objects":[
            {"path":"small.stl","count":1,"filaments":[1],"pos_x":[60],"pos_y":[70]},
            {"path":"large.stl","count":1,"filaments":[second_filament],"pos_x":[145],"pos_y":[125]}
        ]}]})
        .to_string(),
    )
    .unwrap();
    (settings, filaments)
}

fn assert_native_filament_arrangement(
    root: &Path,
    need_arrange: bool,
    print_sequence: &str,
    second_filament: u8,
    overflow: bool,
) {
    let diagnostic = fs::read_to_string(root.join("00000.log")).unwrap();
    assert!(
        diagnostic.contains(&format!(
            "plate 1, need arrange {}, filaments_count {second_filament}",
            u8::from(need_arrange),
        )),
        "{root:?}"
    );
    assert_eq!(
        diagnostic.contains("finished plate 1's arranging"),
        need_arrange,
        "{root:?}"
    );
    if need_arrange {
        assert!(
            diagnostic.contains(&format!(
                "\"is_seq_print\":{}",
                u8::from(print_sequence == "by object")
            )),
            "{root:?}"
        );
    }
    if overflow {
        assert!(
            diagnostic.contains("arrange failed: ap.name large_1 ap.bed_idx 1, plate index 0"),
            "{root:?}"
        );
        return;
    }
    let gcode = fs::read_to_string(root.join("native/plate_1.gcode")).unwrap();
    assert!(
        gcode.lines().any(|line| line == "; enable_prime_tower = 0"),
        "{root:?}"
    );
    for (tool, present) in [("T0", true), ("T1", second_filament == 2)] {
        assert_eq!(
            gcode.lines().any(|line| line == tool),
            present,
            "{tool}: {root:?}"
        );
    }
}

fn compare_filament_outputs(root: &Path, overflow: bool) {
    let [native, ares] = [root.join("native"), root.join("ares")];
    let expected = if overflow {
        &["result.json"][..]
    } else {
        &["plate_1.gcode", "result.json"][..]
    };
    for dir in [&native, &ares] {
        assert_eq!(inventory(dir), expected, "{dir:?}");
    }
    if overflow {
        compare_failure_reports(&native, &ares);
    } else {
        assert_eq!(
            normalized_report(&ares),
            normalized_report(&native),
            "{root:?}"
        );
        assert!(
            normalized_gcode(&ares.join("plate_1.gcode"))
                == normalized_gcode(&native.join("plate_1.gcode")),
            "G-code differs at {root:?}"
        );
    }
}
