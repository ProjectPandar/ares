use super::common::*;
use serde_json::json;
#[test]
fn sibling_user_process_presets_load_in_any_order_and_missing_parent_is_skipped() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = Case::new("sibling", &["Creality", "OrcaFilamentLibrary"]);
    let parent = case.write_user(
        "process/ZZ Parent.json",
        json!({
            "type": "process",
            "inherits": CREALITY_PROCESS,
            "print_settings_id": "ZZ Parent",
            "wall_loops": "4"
        }),
    );
    let child = case.write_user(
        "process/AA Child.json",
        json!({
            "type": "process",
            "inherits": "ZZ Parent",
            "print_settings_id": "AA Child",
            "sparse_infill_density": "30%"
        }),
    );
    let grandchild = case.write_user(
        "process/00 Grandchild.json",
        json!({
            "type": "process",
            "inherits": "AA Child",
            "print_settings_id": "00 Grandchild",
            "top_shell_layers": "5"
        }),
    );
    let orphan = case.write_user(
        "process/MM Orphan.json",
        json!({
            "type": "process",
            "inherits": "No Such Parent",
            "print_settings_id": "MM Orphan"
        }),
    );
    let system_child = case.write_user(
        "process/NN System Child.json",
        json!({
            "type": "process",
            "inherits": CREALITY_PROCESS,
            "print_settings_id": "NN System Child",
            "wall_loops": "2"
        }),
    );
    // Parent is named after child alphabetically, grandchild before both, and an orphan sits beside them.
    assert!(parent.exists() && child.exists() && grandchild.exists() && orphan.exists());
    let machine = case.write_user(
        "machine/My printer.json",
        json!({
            "type": "machine",
            "inherits": "Creality Ender-3 0.4 nozzle",
            "printer_settings_id": "My printer"
        }),
    );
    let filament = case.write_user(
        "filament/My filament.json",
        json!({
            "type": "filament",
            "inherits": "Creality Generic PLA",
            "filament_settings_id": ["My filament"],
            "filament_id": "Pxyz"
        }),
    );
    for (file, expected) in [
        (
            &child,
            vec![("wall_loops", "4"), ("sparse_infill_density", "30%")],
        ),
        (
            &grandchild,
            vec![("wall_loops", "4"), ("sparse_infill_density", "30%")],
        ),
        (&system_child, vec![("wall_loops", "2")]),
    ] {
        let settings = format!("{};{}", machine.display(), file.display());
        let argv = vec![
            arg("--datadir"),
            case.data.clone().into(),
            arg("--load-settings"),
            arg(settings),
            arg("--load-filaments"),
            filament.clone().into(),
            arg("--curr-bed-type"),
            arg("High Temp Plate"),
            arg("--slice"),
            arg("0"),
            arg("--outputdir"),
            arg("out"),
            repo_root().join(STL).into(),
        ];
        let success = case.run_both(&runner, &argv);
        assert!(success, "{:?}: {}", case.root, file.display());
        let native = gcode(&case.root.join("native/cwd"));
        let ares = gcode(&case.root.join("ares/cwd"));
        assert_eq!(
            normalized_gcode(&ares),
            normalized_gcode(&native),
            "{:?}",
            case.root
        );
        let text = String::from_utf8_lossy(&native);
        for (key, value) in expected {
            assert!(
                text.lines()
                    .any(|line| line == format!("; {key} = {value}")),
                "{:?}: missing {key} = {value}",
                case.root
            );
        }
    }
}
