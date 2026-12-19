use super::super::direct_stl_slice::{inventory, normalized_report};
use super::{
    Command, OrcaRunner, Path, Value, artifacts, fs, json, normalized_gcode, presets, square_stl,
    success,
};

#[test]
fn fixed_list_without_object_settings_keeps_process_walls() {
    compare(false, false);
}

#[test]
fn arranged_list_without_object_settings_keeps_process_walls() {
    compare(true, false);
}

#[test]
fn fixed_list_applies_object_wall_override() {
    compare(false, true);
}

#[test]
fn arranged_list_applies_object_wall_override() {
    compare(true, true);
}

fn compare(need_arrange: bool, override_walls: bool) {
    let mut object = json!({
        "path":"small.stl", "count":1, "filaments":[1], "pos_x":[110], "pos_y":[110]
    });
    if override_walls {
        object["print_params"] = json!({"wall_loops":"1"});
    }
    compare_plate(
        json!({"plate_name":"ObjectSettings", "objects":[object]}),
        need_arrange,
        if override_walls { 0 } else { 5 },
    );
}

pub(super) fn compare_plate(plate: Value, need_arrange: bool, inner_walls: usize) {
    compare_plate_with_check(plate, need_arrange, |gcode, root| {
        assert_eq!(
            gcode
                .lines()
                .filter(|&line| line == ";TYPE:Inner wall")
                .count(),
            inner_walls,
            "{root:?}"
        );
    });
}

pub(super) fn compare_plate_with_check(
    mut plate: Value,
    need_arrange: bool,
    check_native_gcode: impl FnOnce(&str, &Path),
) {
    plate["need_arrange"] = json!(need_arrange);
    compare_list_with_check(json!({"plates":[plate]}), 1, check_native_gcode);
}

pub(super) fn compare_list_with_check(
    manifest: Value,
    selected: u32,
    check_native_gcode: impl FnOnce(&str, &Path),
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("assembly-list-settings-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let (settings, filament) = presets(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    fs::write(root.join("small.stl"), square_stl([-5.0, -5.0], 10.0, 1.0)).unwrap();
    fs::write(root.join("list.json"), manifest.to_string()).unwrap();
    let shared = [
        "--load-assemble-list",
        "list.json",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filament,
    ];
    let run = |cmd: &mut Command, dir: &str| {
        fs::create_dir(root.join(dir)).unwrap();
        cmd.current_dir(&root).args(shared);
        let output = super::run_maybe_native(cmd, &root, dir);
        fs::write(root.join(format!("{dir}.stdout")), &output.stdout).unwrap();
        fs::write(root.join(format!("{dir}.stderr")), &output.stderr).unwrap();
        fs::write(
            root.join(format!("{dir}.exit")),
            format!("{:?}\n", output.status.code()),
        )
        .unwrap();
        success(output, &root);
    };
    let plate_arg = selected.to_string();
    let gcode_name = format!("plate_{selected}.gcode");
    run(
        Command::new(runner.bin()).args([
            "--slice",
            &plate_arg,
            "--debug",
            "5",
            "--outputdir",
            "native",
        ]),
        "native",
    );
    let log = fs::read_to_string(root.join("00000.log")).unwrap();
    for (index, plate) in manifest["plates"].as_array().unwrap().iter().enumerate() {
        let plate_id = index + 1;
        assert_eq!(
            log.contains(&format!("finished plate {plate_id}'s arranging")),
            plate["need_arrange"].as_bool().unwrap(),
            "{root:?}"
        );
    }
    let gcode = fs::read_to_string(root.join("native").join(&gcode_name)).unwrap();
    assert!(
        gcode.lines().any(|line| line == ";TYPE:Outer wall"),
        "{root:?}"
    );
    check_native_gcode(&gcode, &root);
    run(
        Command::new(env!("CARGO_BIN_EXE_ares")).args([
            "slice",
            "--plate",
            &plate_arg,
            "-o",
            &format!("ares/{gcode_name}"),
        ]),
        "ares",
    );
    let [native, ares] = [root.join("native"), root.join("ares")];
    for dir in [&native, &ares] {
        assert_eq!(
            inventory(dir),
            [gcode_name.as_str(), "result.json"],
            "{dir:?}"
        );
    }
    assert_eq!(
        normalized_report(&native),
        normalized_report(&ares),
        "{root:?}"
    );
    assert!(
        normalized_gcode(&native.join(&gcode_name)) == normalized_gcode(&ares.join(&gcode_name)),
        "G-code differs at {root:?}"
    );
}
