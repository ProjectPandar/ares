use super::{
    OrcaRunner, artifacts, fixture, fs, json, normalized_gcode, presets, square_stl, success,
};
use std::process::Command;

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
        let result = command.current_dir(&root).args(shared).output().unwrap();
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
