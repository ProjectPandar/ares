use std::{fs, path::Path};

use serde_json::{Value, json};

use super::super::{SETTINGS, STL, invoke, read_members, write_inputs};
use crate::OrcaRunner;

fn export_plate_json(
    runner: &OrcaRunner,
    tag: &str,
    process_patch: impl FnOnce(&mut Value),
    extra_args: &[&str],
) -> [Value; 2] {
    let root = runner.work_dir().join(tag);
    let native_cwd = root.join("native").join("run");
    let ares_cwd = root.join("ares").join("run");
    fs::create_dir_all(&native_cwd).unwrap();
    fs::create_dir_all(&ares_cwd).unwrap();
    write_inputs(&native_cwd);
    let mut process: Value =
        serde_json::from_slice(&fs::read(native_cwd.join("process.json")).unwrap()).unwrap();
    process_patch(&mut process);
    fs::write(
        native_cwd.join("process.json"),
        serde_json::to_vec(&process).unwrap(),
    )
    .unwrap();
    for file in ["machine.json", "process.json", "filament.json", STL] {
        fs::copy(native_cwd.join(file), ares_cwd.join(file)).unwrap();
    }
    let mut argv = SETTINGS.to_vec();
    argv.extend_from_slice(extra_args);
    argv.extend(["--slice", "0", "--export-3mf", "export.3mf", STL]);
    let run = |bin: &Path, cwd: &Path, engine: &str| {
        assert_eq!(
            invoke(bin, cwd, &argv),
            Some(0),
            "{engine} export failed in {}",
            cwd.display()
        );
        let members = read_members(&cwd.join("export.3mf"));
        let bytes = &members
            .iter()
            .find(|entry| entry.name == "Metadata/plate_1.json")
            .expect("Metadata/plate_1.json present")
            .bytes;
        serde_json::from_slice::<Value>(bytes).unwrap()
    };
    [
        run(runner.bin(), &native_cwd, "native"),
        run(Path::new(env!("CARGO_BIN_EXE_ares")), &ares_cwd, "ares"),
    ]
}

#[test]
fn direct_stl_bed_type_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (tag, bed_type, expected, extra) in [
        ("hot", "High Temp Plate", "hot_plate", &[][..]),
        ("tex-pei", "Textured PEI Plate", "textured_plate", &[][..]),
        (
            "tex-pei-arr",
            "Textured PEI Plate",
            "textured_plate",
            &["--arrange", "1"][..],
        ),
        (
            "tex-cool",
            "Textured Cool Plate",
            "textured_cool_plate",
            &[][..],
        ),
        ("supertack", "Supertack Plate", "supertack_plate", &[][..]),
    ] {
        let [native, ares] = export_plate_json(
            &runner,
            tag,
            |process| {
                process["curr_bed_type"] = json!(bed_type);
            },
            extra,
        );
        assert_eq!(native["bed_type"], expected, "Native bed_type for {tag}");
        assert_eq!(ares, native, "plate_1.json for {tag}");
    }
}

#[test]
fn direct_stl_print_sequence_by_object_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (tag, extra) in [("by-obj", &[][..]), ("by-obj-arr", &["--arrange", "1"][..])] {
        let [native, ares] = export_plate_json(
            &runner,
            tag,
            |process| {
                process["print_sequence"] = json!("by object");
            },
            extra,
        );
        assert_eq!(
            native["is_seq_print"], true,
            "Native is_seq_print for {tag}"
        );
        assert_eq!(ares, native, "plate_1.json for {tag}");
    }
}
