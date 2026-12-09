use std::fs;

use serde_json::json;

use crate::{
    OrcaRunner,
    presets::VendorProfiles,
    runner::{application, join_paths, repo_root, stages, write_preset},
};

const MESSAGE: &str = concat!(
    "Param values in 3mf/config error: \n",
    "bridge_line_width: Bridge line width must not exceed nozzle diameter: 0.600000\n",
);

#[test]
fn unsliced_stl_export_rejects_bridge_width_above_smallest_nozzle() {
    export_mixed_u1(None);
}

#[test]
fn unsliced_stl_export_accepts_bridge_width_equal_to_smallest_nozzle() {
    export_mixed_u1(Some("0.4"));
}

fn export_mixed_u1(width: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let repo = repo_root();
    let profiles =
        VendorProfiles::load(&repo.join("OrcaSlicer/resources/profiles"), "Snapmaker").unwrap();
    let printer = "Snapmaker U1 (0.4+0.6 nozzle)";
    let selection = crate::select_printer(&profiles, "Snapmaker", printer).unwrap();
    let mut process = profiles.process(&selection.process).unwrap();
    if let Some(width) = width {
        process.insert("bridge_line_width".to_owned(), json!(width));
    }
    let machine_path = root.join("machine.json");
    let process_path = root.join("process.json");
    let filament_path = root.join("filament.json");
    write_preset(
        &machine_path,
        "machine",
        &profiles.machine(printer).unwrap(),
    )
    .unwrap();
    write_preset(&process_path, "process", &process).unwrap();
    write_preset(
        &filament_path,
        "filament",
        &profiles.filament(&selection.filaments[0]).unwrap(),
    )
    .unwrap();
    let native_dir = root.join("native");
    let ares_dir = root.join("ares");
    fs::create_dir(&native_dir).unwrap();
    fs::create_dir(&ares_dir).unwrap();
    let mesh = repo.join("tests/parity/cube10.stl");
    let settings = join_paths([&machine_path, &process_path].into_iter());
    let args = [
        "--load-settings",
        &settings,
        "--load-filaments",
        filament_path.to_str().unwrap(),
        "--arrange",
        "1",
        "--export-3mf",
        "output.3mf",
        mesh.to_str().unwrap(),
    ];
    let native = stages::run_live(
        runner.bin(),
        args.map(str::to_owned),
        stages::Stage::Export,
        &native_dir,
    );
    if width.is_none() {
        let error = native.unwrap_err().captured.unwrap();
        assert_eq!(error.code, Some(if cfg!(unix) { 238 } else { -18 }));
        assert_eq!(error.stderr, MESSAGE.as_bytes(), "{root:?}");
        assert!(!native_dir.join("output.3mf").exists());
    } else {
        native.unwrap();
        assert!(native_dir.join("output.3mf").is_file());
    }
    let ares = application::cli_command()
        .args(args)
        .current_dir(&ares_dir)
        .output()
        .unwrap();
    fs::write(ares_dir.join("stdout"), &ares.stdout).unwrap();
    fs::write(ares_dir.join("stderr"), &ares.stderr).unwrap();
    fs::write(ares_dir.join("exit"), ares.status.to_string()).unwrap();
    if let Some(width) = width {
        assert!(ares.status.success(), "{root:?}");
        for dir in [native_dir, ares_dir] {
            let settings =
                application::settings(&fs::read(dir.join("output.3mf")).unwrap()).unwrap();
            assert_eq!(settings["bridge_line_width"], width, "{dir:?}");
            assert_eq!(
                settings["nozzle_diameter"],
                json!(["0.4", "0.4", "0.6", "0.6"]),
                "{dir:?}"
            );
        }
    } else {
        assert_eq!(
            ares.status.code(),
            Some(if cfg!(unix) { 238 } else { -18 }),
            "{root:?}"
        );
        assert_eq!(ares.stderr, MESSAGE.as_bytes(), "{root:?}");
        assert!(!ares_dir.join("output.3mf").exists(), "{root:?}");
    }
}
