use super::super::direct_stl_slice::{inventory, normalized_report};
use super::{Command, OrcaRunner, artifacts, fs, json, normalized_gcode, presets, square_stl};

#[test]
fn cli_assemble_list_keeps_fixed_plate_two() {
    compare_list("fixed", [false, false], 2, false);
}

#[test]
fn cli_assemble_list_arranges_plate_two_beside_fixed_plate_one() {
    compare_list("mixed", [false, true], 2, false);
}

#[test]
fn cli_assemble_list_arranges_both_plates_independently() {
    compare_list("both", [true, true], 1, false);
}

#[test]
fn cli_assemble_list_reports_overflow_on_unselected_plate() {
    compare_list("unselected-overflow", [true, false], 2, true);
}

fn compare_list(case: &str, arrange: [bool; 2], selected: u32, overflow: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("assembly-multiplate-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let (settings, filament) = presets(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    fs::write(root.join("small.stl"), square_stl([-5.0, -5.0], 10.0, 1.0)).unwrap();
    fs::write(root.join("large.stl"), square_stl([-7.0, -7.0], 14.0, 8.0)).unwrap();
    let small = json!({"path":"small.stl", "count":1, "filaments":[1], "pos_x":[60], "pos_y":[70]});
    let large =
        json!({"path":"large.stl", "count":1, "filaments":[1], "pos_x":[145], "pos_y":[125]});
    let first = if overflow {
        fs::write(
            root.join("wide.stl"),
            square_stl([-62.5, -62.5], 125.0, 1.0),
        )
        .unwrap();
        vec![
            json!({"path":"wide.stl", "count":1, "filaments":[1], "pos_x":[110], "pos_y":[110]});
            2
        ]
    } else {
        vec![small.clone()]
    };
    fs::write(
        root.join("list.json"),
        json!({"plates":[
            {"plate_name":"first", "need_arrange":arrange[0], "objects":first},
            {"plate_name":"second", "need_arrange":arrange[1], "objects":[small,large]}
        ]})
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
        fs::create_dir(root.join(dir)).unwrap();
        command.current_dir(&root).args(shared);
        let result = super::run_maybe_native(command, &root, dir);
        fs::write(root.join(format!("{dir}.stderr")), &result.stderr).unwrap();
        fs::write(root.join(format!("{dir}.stdout")), &result.stdout).unwrap();
        fs::write(
            root.join(format!("{dir}.exit")),
            format!("{:?}\n", result.status.code()),
        )
        .unwrap();
        result
    };
    let selection = selected.to_string();
    let gcode = format!("plate_{selected}.gcode");
    let native = run(
        Command::new(runner.bin()).args([
            "--slice",
            &selection,
            "--debug",
            "5",
            "--outputdir",
            "native",
        ]),
        "native",
    );
    assert_eq!(
        native.status.code(),
        Some(if overflow { 235 } else { 0 }),
        "{root:?}: {native:?}"
    );
    let diagnostic = fs::read_to_string(root.join("00000.log")).unwrap();
    if overflow {
        assert!(
            diagnostic.contains("arrange failed: ap.name wide_1 ap.bed_idx 2, plate index 0"),
            "{root:?}"
        );
    } else {
        for (index, arrange) in arrange.into_iter().enumerate() {
            let plate = index + 1;
            assert!(
                diagnostic.contains(&format!(
                    "plate {plate}, need arrange {}, filaments_count 1",
                    u8::from(arrange)
                )),
                "{root:?}"
            );
            assert_eq!(
                diagnostic.contains(&format!("finished plate {plate}'s arranging")),
                arrange,
                "{root:?}"
            );
        }
    }
    let ares = run(
        Command::new(env!("CARGO_BIN_EXE_ares")).args([
            "slice",
            "--plate",
            &selection,
            "-o",
            &format!("ares/{gcode}"),
        ]),
        "ares",
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{root:?}: {ares:?}"
    );
    let [native, ares] = [root.join("native"), root.join("ares")];
    let expected = if overflow {
        &["result.json"][..]
    } else {
        &[gcode.as_str(), "result.json"][..]
    };
    for dir in [&native, &ares] {
        assert_eq!(inventory(dir), expected, "{dir:?}");
    }
    let report = normalized_report(&native);
    assert_eq!(
        report["return_code"],
        if overflow { -21 } else { 0 },
        "{root:?}"
    );
    assert_eq!(
        report["plate_index"],
        if overflow { 0 } else { selected },
        "{root:?}"
    );
    assert_eq!(normalized_report(&ares), report, "{root:?}");
    if !overflow {
        assert!(
            normalized_gcode(&ares.join(&gcode)) == normalized_gcode(&native.join(&gcode)),
            "G-code differs at {root:?}"
        );
    }
}
