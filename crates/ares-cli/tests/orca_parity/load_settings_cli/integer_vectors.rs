use std::{fs, os::unix::fs::symlink, path::Path};

use serde_json::{Value, json};

use crate::{
    OrcaRunner, golden,
    runner::stages::{self, FailureKind, Stage, StageError},
};

#[test]
fn stock_scalar_fan_vector_with_suffix_matches_native_whole_file() {
    stock(
        "Sovol",
        "Sovol SV08 MAX 0.2 nozzle",
        "0.10mm Standard @Sovol SV08 MAX 0.2 nozzle",
        "Generic PLA @Sovol SV08 MAX",
    );
}

#[test]
fn inherited_array_fan_vector_with_suffix_matches_native_whole_file() {
    stock(
        "Vzbot",
        "Vzbot 235 AWD 0.4 nozzle",
        "0.20mm Standard @Vzbot",
        "Generic ABS @Vzbot",
    );
}

#[test]
fn stock_plain_integer_fan_vector_matches_native_whole_file() {
    stock(
        "Sovol",
        "Sovol SV08 0.2 nozzle",
        "0.10mm Standard @Sovol SV08 0.2 nozzle",
        "Generic PLA @Sovol SV08 0.2 nozzle",
    );
}

fn stock(vendor: &str, machine: &str, process: &str, filament: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = std::path::PathBuf::from(
        std::env::var_os("ARES_PARITY_PROFILE_RESOURCES_DIR").expect("pinned profile resources"),
    )
    .join("profiles");
    let mirror = root.join("profiles");
    let process = format!("{vendor}/process/{process}.json");
    mirror_profiles(&source, &mirror, Path::new(&process));
    let settings = format!(
        "{};{}",
        mirror
            .join(format!("{vendor}/machine/{machine}.json"))
            .display(),
        mirror.join(process).display()
    );
    let filament = mirror.join(format!("{vendor}/filament/{filament}.json"));
    let model = root.join("cube20.stl");
    fs::write(&model, cube20()).unwrap();
    let args = [
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--load-settings",
        &settings,
        "--load-filaments",
        filament.to_str().unwrap(),
        model.to_str().unwrap(),
    ]
    .map(str::to_owned);
    let (native, ares) = run(&runner, Stage::Slice, &args);
    assert_admitted(native, "Native");
    assert_admitted(ares, "Ares");
    let gcode = |engine: &str| fs::read(root.join(engine).join("out/plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&gcode("native"), &gcode("ares"))
        .unwrap_or_else(|error| panic!("{machine}: {error}; {root:?}"));
}

// Preserve the vendor manifest and inherited files; override only the chosen
// process's tower setting for the one-filament cube.
fn mirror_profiles(source: &Path, target: &Path, process: &Path) {
    fs::create_dir(target).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        let target = target.join(&name);
        if let Ok(relative) = process.strip_prefix(Path::new(&name)) {
            if relative.as_os_str().is_empty() {
                let mut fields = read_json(&entry.path());
                fields["enable_prime_tower"] = json!("0");
                fs::write(target, serde_json::to_vec(&fields).unwrap()).unwrap();
            } else {
                mirror_profiles(&entry.path(), &target, relative);
            }
        } else {
            symlink(entry.path(), target).unwrap();
        }
    }
}

// Binary STL for an origin-centered 20 mm cube on Z=0, with outward winding.
fn cube20() -> Vec<u8> {
    let vertices: [[f32; 3]; 8] = [
        [-10.0, -10.0, 0.0],
        [10.0, -10.0, 0.0],
        [10.0, 10.0, 0.0],
        [-10.0, 10.0, 0.0],
        [-10.0, -10.0, 20.0],
        [10.0, -10.0, 20.0],
        [10.0, 10.0, 20.0],
        [-10.0, 10.0, 20.0],
    ];
    let faces = [
        ([0, 3, 2, 1], [0.0_f32, 0.0, -1.0]),
        ([4, 5, 6, 7], [0.0, 0.0, 1.0]),
        ([0, 1, 5, 4], [0.0, -1.0, 0.0]),
        ([1, 2, 6, 5], [1.0, 0.0, 0.0]),
        ([2, 3, 7, 6], [0.0, 1.0, 0.0]),
        ([3, 0, 4, 7], [-1.0, 0.0, 0.0]),
    ];
    let mut stl = b"Ares stock preset scan: 20 mm cube".to_vec();
    stl.resize(80, 0);
    stl.extend(12_u32.to_le_bytes());
    for ([a, b, c, d], normal) in faces {
        for triangle in [[a, b, c], [a, c, d]] {
            for value in normal
                .into_iter()
                .chain(triangle.into_iter().flat_map(|i| vertices[i]))
            {
                stl.extend(value.to_le_bytes());
            }
            stl.extend([0, 0]);
        }
    }
    stl
}

#[test]
fn signed_padded_and_suffixed_integer_slots_export_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let key = "initial_layer_fan_speed";
    let root = runner.work_dir();
    let args = synthetic_args(
        root,
        key,
        [" \t+40%  ", " \t-1 auto  "],
        &["--export-settings", "settings.json"],
    );
    let (native, ares) = run(&runner, Stage::Export, &args);
    assert_admitted(native, "Native");
    let expected = read_json(&root.join("native/settings.json"));
    assert_eq!(expected[key].as_array().unwrap().len(), 2, "{root:?}");
    assert_admitted(ares, "Ares");
    let actual = read_json(&root.join("ares/settings.json"));
    assert_eq!(actual[key], expected[key], "{root:?}");
}

#[test]
fn prefixed_nullable_integer_keeps_nil_slot_for_native_range_diagnostic() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let key = "filament_flush_temp";
    let args = synthetic_args(
        root,
        key,
        [" \t+215C  ", " nil "],
        &["--slice", "1", "--outputdir", "out"],
    );
    let (native, ares) = run(&runner, Stage::Slice, &args);
    let native = native.expect_err("Native must reject the nil range value");
    assert!(native.input_rejection(key), "{native}; {root:?}");
    let native = native.captured.unwrap();
    let native_diagnostic = String::from_utf8_lossy(&native.stderr);
    assert!(
        native_diagnostic
            .lines()
            .any(|line| line.starts_with(key) && line.contains(",nil")),
        "Native did not validate the nullable vector: {native_diagnostic}; {root:?}"
    );
    let ares = ares.expect_err("Ares must reject the same nil range value");
    assert_eq!(ares.kind, FailureKind::Process, "{ares}; {root:?}");
    let ares = ares.captured.unwrap();
    let ares_diagnostic = String::from_utf8_lossy(&ares.stderr);
    assert_eq!(ares.code, native.code, "{ares_diagnostic}; {root:?}");
    assert_eq!(ares_diagnostic, native_diagnostic, "{root:?}");
}

fn synthetic_args(root: &Path, key: &str, tokens: [&str; 2], action: &[&str]) -> Vec<String> {
    let write = |file: &str, fields: &Value| {
        let path = root.join(file);
        fs::write(&path, serde_json::to_vec(fields).unwrap()).unwrap();
        path.to_str().unwrap().to_owned()
    };
    let machine = write(
        "machine.json",
        &json!({
            "type": "machine", "name": "Synthetic single nozzle", "from": "system",
            "printer_technology": "FFF", "printable_height": "200",
            "printable_area": ["0x0", "200x0", "200x200", "0x200"],
            "nozzle_diameter": ["0.4"], "printer_extruder_id": ["1"],
            "printer_extruder_variant": ["Direct Drive Standard"], "layer_change_gcode": "G92 E0"
        }),
    );
    let process = write(
        "process.json",
        &json!({
            "type": "process", "name": "Synthetic walls", "from": "system",
            "compatible_printers": ["Synthetic single nozzle"], "layer_height": "0.2",
            "initial_layer_print_height": "0.2", "sparse_infill_density": "0%",
            "top_shell_layers": "0", "bottom_shell_layers": "0", "enable_prime_tower": "0"
        }),
    );
    let model = root.join("cube20.stl");
    fs::write(&model, cube20()).unwrap();
    let filaments = tokens
        .into_iter()
        .enumerate()
        .map(|(index, token)| {
            write(&format!("filament-{index}.json"), &json!({
                "type": "filament", "name": format!("Synthetic PLA {}", index + 1),
                "from": "system", "filament_id": "SYNTH_PLA", "filament_diameter": ["1.75"],
                "filament_is_support": ["0"], "filament_extruder_variant": ["Direct Drive Standard"],
                (key): [token]
            }))
        })
        .collect::<Vec<_>>()
        .join(";");
    let settings = format!("{machine};{process}");
    action
        .iter()
        .copied()
        .chain([
            "--load-settings",
            &settings,
            "--load-filaments",
            &filaments,
            model.to_str().unwrap(),
        ])
        .map(str::to_owned)
        .collect()
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn run(
    runner: &OrcaRunner,
    stage: Stage,
    args: &[String],
) -> (Result<(), StageError>, Result<(), StageError>) {
    let [native, ares] = [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ]
    .map(|(engine, binary)| {
        let work = runner.work_dir().join(engine);
        fs::create_dir_all(work.join("out")).unwrap();
        stages::run_exact_with_env(binary, args.iter().cloned(), &[], stage, &work)
    });
    (native, ares)
}

fn assert_admitted(result: Result<(), StageError>, engine: &str) {
    if let Err(error) = result {
        let stderr = error
            .captured
            .as_ref()
            .map_or(&[][..], |output| output.stderr.as_slice());
        panic!("{engine}: {error}; {}", String::from_utf8_lossy(stderr));
    }
}
