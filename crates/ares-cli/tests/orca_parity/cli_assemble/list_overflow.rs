use super::super::direct_stl_slice::{inventory, normalized_report};
use super::{
    Command, OrcaRunner, Value, artifacts, fs, json, normalized_gcode, presets, square_stl,
};

#[test]
fn cli_assemble_list_fits_one_square() {
    compare_arrangement(false);
}

#[test]
fn cli_assemble_list_reports_off_plate_arrange_result() {
    compare_arrangement(true);
}

fn compare_arrangement(overflow: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(if overflow {
            "assembly-overflow-"
        } else {
            "assembly-fits-"
        })
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let (settings, filament) = presets(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    fs::write(
        root.join("wide.stl"),
        square_stl([-62.5, -62.5], 125.0, 1.0),
    )
    .unwrap();
    let wide = json!({"path":"wide.stl", "count":1, "filaments":[1], "pos_x":[110], "pos_y":[110]});
    let objects = vec![wide; if overflow { 2 } else { 1 }];
    fs::write(
        root.join("list.json"),
        json!({"plates":[{"plate_name":"wide", "need_arrange":true, "objects":objects}]})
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
    let expected = if overflow { 235 } else { 0 };
    let native = run(
        Command::new(runner.bin()).args(["--slice", "1", "--debug", "5", "--outputdir", "native"]),
        "native",
    );
    assert_eq!(native.status.code(), Some(expected), "{root:?}: {native:?}");
    let diagnostic = fs::read_to_string(root.join("00000.log")).unwrap();
    assert!(
        diagnostic.contains("finished plate 1's arranging"),
        "{root:?}"
    );
    if overflow {
        assert!(
            diagnostic.contains("arrange failed: ap.name wide_1 ap.bed_idx 1, plate index 0"),
            "{root:?}"
        );
    }
    let ares = run(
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
        ares.status.code(),
        native.status.code(),
        "{root:?}: {ares:?}"
    );
    let [native, ares] = [root.join("native"), root.join("ares")];
    let expected_files = if overflow {
        &["result.json"][..]
    } else {
        &["plate_1.gcode", "result.json"][..]
    };
    for dir in [&native, &ares] {
        assert_eq!(inventory(dir), expected_files, "{dir:?}");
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

pub(super) fn compare_failure_reports(native: &std::path::Path, ares: &std::path::Path) {
    let report = |dir: &std::path::Path| {
        serde_json::from_slice::<Value>(&fs::read(dir.join("result.json")).unwrap())
            .unwrap()
            .as_object()
            .unwrap()
            .clone()
    };
    let ares_dir = ares;
    let (mut native, mut ares) = (report(native), report(ares));
    assert_eq!(native["return_code"], -21);
    assert_eq!(native["plate_index"], 0);
    assert_eq!(
        native["error_string"],
        "An error occurred when auto-arranging object(s)."
    );
    // OrcaSlicer.cpp:258–259 leaves both timings uninitialized on this exit.
    for field in ["prepare_time", "export_time"] {
        assert_eq!(
            ares.remove(field).and_then(|value| value.as_u64()),
            Some(0),
            "{field}: {ares_dir:?}"
        );
        let _ = native.remove(field);
    }
    assert_eq!(ares, native, "{ares_dir:?}");
}
