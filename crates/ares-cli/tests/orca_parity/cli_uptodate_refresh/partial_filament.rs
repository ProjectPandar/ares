//! Per-slot retained filament refresh with one explicit replacement.
use std::{ffi::OsString, fs, path::Path};

use serde_json::json;

use super::{
    gcodes_support::{COLUMNS, config, decode_strings, repack_file},
    {OrcaRunner, artifact_dir},
};
use crate::{
    case_support::cli_no_check::{inventory, run},
    golden::compare_ordered_bytes_generator_only,
    load_settings_cli::banner_normalized,
    native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

const DENSITY: &str = "filament_density";
const START: &str = "filament_start_gcode";
const END: &str = "filament_end_gcode";

const SAVED_START_1: &str = "M117 SAVED SLOT 1\n";
const SAVED_START_2: &str = "M117 SAVED SLOT 2\n";
const SAVED_END_1: &str = "M117 SAVED END 1\n";
const SAVED_END_2: &str = "M117 SAVED END 2\n";

#[test]
fn partial_refresh_changes_only_unlisted_filament_slot_on_all_plates() {
    compare("0");
}

#[test]
fn partial_refresh_changes_only_unlisted_filament_slot_on_selected_plate() {
    compare("1");
}

fn compare(selection: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture();
    let cases = [
        ("omitted", false, false),
        ("replacement", true, false),
        ("partial", true, true),
        ("full", false, true),
    ];
    // Establish every Native result before invoking Ares for this selector.
    let [
        native_omitted,
        native_replacement,
        native_refresh,
        native_full,
    ] = cases.map(|case| slice(runner.bin(), &root, "native", selection, case));
    let [ares_omitted, ares_replacement, ares_refresh, ares_full] = cases.map(|case| {
        slice(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &root,
            "ares",
            selection,
            case,
        )
    });
    for (native, ares) in [
        (&native_omitted, &ares_omitted),
        (&native_refresh, &ares_refresh),
        (&native_full, &ares_full),
    ] {
        compare_ordered_bytes_generator_only(native, ares)
            .unwrap_or_else(|error| panic!("{root:?}: {error}"));
    }
    for (case, _, _) in cases {
        let read = |engine| {
            fs::read(root.join(format!("{engine}-{case}/result.normalized.json"))).unwrap()
        };
        assert!(
            read("native") == read("ares"),
            "result report: {root:?} {case}"
        );
    }

    assert_eq!(values(&native_replacement, DENSITY), ["9.81", "9.92"]);
    assert_eq!(values(&ares_replacement, DENSITY), ["9.81", "9.92"]);
    assert_eq!(values(&native_refresh, DENSITY), ["9.81", "1.32"]);
    assert_eq!(
        decode_strings(&native_refresh, START),
        [
            "M117 EXPLICIT SLOT 1\n",
            "; filament start gcode\n{if  (bed_temperature[current_extruder] >55)||(bed_temperature_initial_layer[current_extruder] >55)}M106 P3 S200\n{elsif(bed_temperature[current_extruder] >50)||(bed_temperature_initial_layer[current_extruder] >50)}M106 P3 S150\n{elsif(bed_temperature[current_extruder] >45)||(bed_temperature_initial_layer[current_extruder] >45)}M106 P3 S50\n{endif}\nM142 P1 R35 S40\n{if activate_air_filtration[current_extruder] && support_air_filtration}\nM106 P3 S{during_print_exhaust_fan_speed_num[current_extruder]} \n{endif}",
        ]
    );
    assert_eq!(
        decode_strings(&native_refresh, END),
        ["M117 EXPLICIT END 1\n", "; filament end gcode \n\n",]
    );
    assert_eq!(columns(&native_refresh), ["enable_prime_tower", "", "", ""]);

    // The replacement-only control has known unrelated BBL footer differences.
    // The active premise and the retained-only controls compare complete G-code.
    assert_eq!(values(&native_omitted, DENSITY), ["9.91", "9.92"]);
    assert_ne!(values(&native_full, DENSITY), ["9.91", "9.92"]);
    assert_eq!(values(&ares_refresh, DENSITY), ["9.81", "1.32"]);
    assert_eq!(
        decode_strings(&ares_refresh, START),
        decode_strings(&native_refresh, START)
    );
    assert_eq!(
        decode_strings(&ares_refresh, END),
        decode_strings(&native_refresh, END)
    );
    assert_eq!(columns(&ares_refresh), columns(&native_refresh));
}

pub(in crate::case_support) fn fixture() -> std::path::PathBuf {
    fixture_with(|_| {})
}

pub(in crate::case_support) fn fixture_with(
    customize: impl FnOnce(&mut serde_json::Map<String, serde_json::Value>),
) -> std::path::PathBuf {
    let base =
        fs::read(repo_root().join("tests/parity/bbl-layer-object-labels/one-object.3mf")).unwrap();
    let root = artifact_dir();
    repack_file(&base, &root.join("project.3mf"), |saved| {
        saved[DENSITY] = json!(["9.91", "9.92"]);
        saved[START] = json!([SAVED_START_1, SAVED_START_2]);
        saved[END] = json!([SAVED_END_1, SAVED_END_2]);
        saved[COLUMNS] = json!(["", "", "", ""]);
        saved["upward_compatible_machine"] = json!([]);
        customize(saved);
    });
    write_replacement(&root);
    root
}

fn write_replacement(root: &Path) {
    fs::write(
        root.join("replacement.json"),
        serde_json::to_vec(&json!({
            "type": "filament",
            "name": "Bambu PLA Basic @BBL X1C",
            "from": "system",
            "instantiation": "true",
            "version": "2.5.0",
            "filament_id": "GFPARTIAL",
            "filament_density": ["9.81"],
            "filament_extruder_variant": ["Direct Drive Standard"],
            // Supply the newer retraction options absent from the saved project's older layout.
            "filament_retract_after_wipe": ["0%"],
            "filament_retract_length_nc": ["10"],
            "filament_retract_length_toolchange": ["10"],
            "filament_retract_lift_above": ["0"],
            "filament_retract_lift_below": ["0"],
            "filament_retract_lift_enforce": ["All Surfaces"],
            "filament_retract_restart_extra_toolchange": ["0"],
            "filament_start_gcode": ["M117 EXPLICIT SLOT 1\n"],
            "filament_end_gcode": ["M117 EXPLICIT END 1\n"],
        }))
        .unwrap(),
    )
    .unwrap();
}

fn slice(
    bin: &Path,
    root: &Path,
    engine: &str,
    selection: &str,
    (case, replace, refresh): (&str, bool, bool),
) -> Vec<u8> {
    let mut args = ["--debug", "0", "--slice", selection, "--outputdir", "out"]
        .map(OsString::from)
        .to_vec();
    if replace {
        args.push("--load-filaments".into());
        args.push(root.join("replacement.json").into_os_string());
    }
    if refresh {
        args.push("--uptodate".into());
    }
    args.push(root.join("project.3mf").into_os_string());
    let label = format!("{engine}-{case}");
    let folder = root.join(&label);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("argv.json"), serde_json::to_vec(&args).unwrap()).unwrap();
    let result = run(bin, root, &label, &args);
    assert_eq!(result.status.code(), Some(0), "{folder:?}");
    let out = folder.join("cwd/out");
    let inventory = inventory(&out);
    fs::write(folder.join("inventory"), inventory.join("\n")).unwrap();
    assert_eq!(inventory, ["plate_1.gcode", "result.json"], "{folder:?}");
    let report = fs::read(out.join("result.json")).unwrap();
    fs::write(
        folder.join("result.normalized.json"),
        result_comparison_bytes(&report),
    )
    .unwrap();
    let gcode = fs::read(out.join("plate_1.gcode")).unwrap();
    fs::write(
        folder.join("plate_1.normalized.gcode"),
        banner_normalized(&gcode),
    )
    .unwrap();
    gcode
}

fn columns(gcode: &[u8]) -> Vec<String> {
    decode_strings(gcode, COLUMNS)
}

fn values(gcode: &[u8], key: &str) -> Vec<String> {
    config(gcode, key).split(',').map(str::to_owned).collect()
}
