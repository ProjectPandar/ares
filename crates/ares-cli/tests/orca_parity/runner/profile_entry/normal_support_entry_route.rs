use std::{fs, path::Path, time::Duration};

use serde_json::Value;

use super::{native_user_presets, write_json};
use crate::{
    golden::compare_ordered_bytes_generator_only,
    runner::{
        OrcaRunner,
        command::{self, Limits},
        repo_root,
        stages::{self, Stage},
    },
};

const SUPPORT_DETOUR: &str = "G1 X124.4 Y124.005 Z.5 F21000\nG1 X125.679 Y122.527";
const SUPPORT_DIRECT: &str = "G1 X125.679 Y122.527 Z.5 F21000";
const OBJECT_DETOUR: &str = concat!(
    "G1 X124.389 Y126.658 Z.6 F21000\n",
    "G1 X121.611 Y126.889\n",
    "G1 X121.611 Y126.439\n",
    "G1 X122.061 Y126.439",
);

#[test]
fn avoidance_on_whole_file() {
    compare_whole_file("1", SUPPORT_DETOUR);
}

#[test]
fn avoidance_off_whole_file() {
    compare_whole_file("0", SUPPORT_DIRECT);
}

#[test]
fn object_entry_keeps_ordered_detour() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let [native, ares] = slice_pair(&runner, "1");
    for (side, gcode) in [("Native", &native), ("Ares", &ares)] {
        assert_eq!(
            entry_route(gcode, "\n;Z:0.6\n", "\nG1 E.5 F3000\n;TYPE:Inner wall\n"),
            OBJECT_DETOUR,
            "{side} object entry; artifacts {:?}",
            runner.work_dir()
        );
    }
}

fn compare_whole_file(avoidance: &str, expected: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let [native, ares] = slice_pair(&runner, avoidance);
    assert_eq!(
        entry_route(
            &native,
            "\n;Z:0.5\n",
            "\nG1 E.5 F3000\n;TYPE:Support interface\n"
        ),
        expected,
        "Native support entry; artifacts {:?}",
        runner.work_dir()
    );
    compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|difference| panic!("{difference}; artifacts {:?}", runner.work_dir()));
}

fn entry_route<'a>(gcode: &'a [u8], layer: &str, after: &str) -> &'a str {
    let (_, at_z) = std::str::from_utf8(gcode)
        .unwrap()
        .split_once(layer)
        .unwrap();
    let chunk = at_z.split("\n;LAYER_CHANGE\n").next().unwrap();
    let (_, entry) = chunk
        .split_once("\nEXCLUDE_OBJECT_START NAME=cantilever.stl_id_0_copy_0\n")
        .unwrap();
    entry.split_once(after).unwrap().0
}

fn slice_pair(runner: &OrcaRunner, avoidance: &str) -> [Vec<u8>; 2] {
    let repo = repo_root();
    let work = runner.work_dir();
    let profiles = native_user_presets::system(
        work,
        &repo.join("OrcaSlicer/resources/profiles"),
        &["Goofoo", "OrcaFilamentLibrary"],
    )
    .join("system");
    let machine = profiles.join("Goofoo/machine/Goofoo GP1 0.4 nozzle.json");
    let process = profiles.join("Goofoo/process/0.20mm Standard @Goofoo GP1.json");
    let filament = profiles.join("OrcaFilamentLibrary/filament/Goofoo/Goofoo ABS @System.json");
    let mut overlay: Value = serde_json::from_slice(&fs::read(&process).unwrap()).unwrap();
    overlay["enable_support"] = "1".into();
    overlay["support_type"] = "normal(auto)".into();
    overlay["independent_support_layer_height"] = "1".into();
    overlay["reduce_crossing_wall"] = avoidance.into();
    write_json(&process, &overlay);
    let input = repo.join("tests/parity/normal-support-entry-route/cantilever.stl");

    [
        (runner.bin().as_path(), "native", Stage::Slice),
        (
            Path::new(env!("CARGO_BIN_EXE_ares")),
            "ares",
            Stage::Application,
        ),
    ]
    .map(|(bin, side, stage)| {
        let dir = work.join(side);
        fs::create_dir_all(dir.join("out")).unwrap();
        command::run_exact(
            bin,
            [
                "--slice".to_owned(),
                "1".to_owned(),
                "--outputdir".to_owned(),
                "out".to_owned(),
                "--load-settings".to_owned(),
                format!("{};{}", machine.display(), process.display()),
                "--load-filaments".to_owned(),
                filament.display().to_string(),
                input.display().to_string(),
            ],
            &[],
            Limits {
                stage,
                work: &dir,
                timeout: Duration::from_secs(300),
            },
        )
        .unwrap_or_else(|error| panic!("{side}: {error}"));
        stages::read(&dir.join("out/plate_1.gcode"), stage).unwrap()
    })
}
