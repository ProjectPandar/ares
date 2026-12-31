//! Same-argv E2E for native `--load-settings`/`--load-filaments`
//! (spec: docs/superpowers/specs/2026-10-09-cli-load-settings-filaments.md).
//! RED: the ares argv does not exist yet — the CLI must accept the native
//! flags, slice the same model with the same preset files, and match the
//! runtime-Native reference whole-file (generator banner normalized).
#![cfg(target_os = "linux")]

#[path = "inherited_legacy_preset_layers.rs"]
mod inherited_legacy_preset_layers;

use std::{fs, path::Path};

use serde_json::{Map, Value};

#[path = "load_settings_cli/argv_case_support.rs"]
mod argv_case_support;
#[path = "load_settings_cli/cli_no_input_option_value.rs"]
mod cli_no_input_option_value;
#[path = "load_settings_cli/direct_stl_compatibility.rs"]
mod direct_stl_compatibility;
#[path = "load_settings_cli/empty_cli_vector_lists.rs"]
mod empty_cli_vector_lists;
#[path = "load_settings_cli/empty_variant_filament_defaults.rs"]
mod empty_variant_filament_defaults;
#[path = "load_settings_cli/export_settings_stdout_routes.rs"]
mod export_settings_stdout_routes;
#[path = "load_settings_cli/filament_colour_cli_palette.rs"]
mod filament_colour_cli_palette;
#[path = "load_settings_cli/first_layer_center.rs"]
mod first_layer_center;
#[path = "load_settings_cli/float_or_percent_vector.rs"]
mod float_or_percent_vector;
#[path = "load_settings_cli/flush_rebuild_triggers.rs"]
mod flush_rebuild_triggers;
#[path = "load_settings_cli/inherited_bookkeeping.rs"]
mod inherited_bookkeeping;
#[path = "load_settings_cli/inherited_metadata_key_case.rs"]
mod inherited_metadata_key_case;
#[path = "load_settings_cli/integer_vectors.rs"]
mod integer_vectors;
#[path = "load_settings_cli/loaded_filament_span.rs"]
mod loaded_filament_span;
#[path = "load_settings_cli/machine_only.rs"]
mod machine_only;
#[path = "load_settings_cli/metadata_collision.rs"]
mod metadata_collision;
#[path = "load_settings_cli/metadata_key_case.rs"]
mod metadata_key_case;
#[path = "load_settings_cli/mixed_slot_flush.rs"]
mod mixed_slot_flush;
#[path = "load_settings_cli/non_variant_filament_set_at.rs"]
mod non_variant_filament_set_at;
#[path = "load_settings_cli/nullable_metadata.rs"]
mod nullable_metadata;
#[path = "load_settings_cli/numeric_prefix_c_locale.rs"]
mod numeric_prefix_c_locale;
#[path = "load_settings_cli/partial_filament_load.rs"]
mod partial_filament_load;
#[path = "load_settings_cli/point_vector_wire_whitespace.rs"]
mod point_vector_wire_whitespace;
#[path = "load_settings_cli/preset_substitution_warnings.rs"]
mod preset_substitution_warnings;
#[path = "load_settings_cli/project_preset_support.rs"]
pub(crate) mod project_preset_support;
#[path = "load_settings_cli/project_presets_saved_export.rs"]
mod project_presets_saved_export;
#[path = "load_settings_cli/raft_support_precision.rs"]
mod raft_support_precision;
#[path = "load_settings_cli/scalar_string.rs"]
mod scalar_string;
#[path = "load_settings_cli/spiral_bottom_surfaces.rs"]
mod spiral_bottom_surfaces;
#[path = "load_settings_cli/spiral_enable_condition.rs"]
mod spiral_enable_condition;
#[path = "load_settings_cli/spiral_gcode_comments.rs"]
mod spiral_gcode_comments;
#[path = "load_settings_cli/spiral_high_precision.rs"]
mod spiral_high_precision;
#[path = "load_settings_cli/spiral_layer_z_feedrate.rs"]
mod spiral_layer_z_feedrate;
#[path = "load_settings_cli/spiral_smooth_flow.rs"]
mod spiral_smooth_flow;
#[path = "load_settings_cli/spiral_witness.rs"]
mod spiral_witness;
#[path = "load_settings_cli/support_path_extrusion.rs"]
mod support_path_extrusion;
#[path = "load_settings_cli/unmatched_variant_flush.rs"]
mod unmatched_variant_flush;
#[path = "load_settings_cli/vendor_bundle_from.rs"]
mod vendor_bundle_from;
#[path = "load_settings_cli/vendor_duplicate_keys.rs"]
mod vendor_duplicate_keys;
#[path = "load_settings_cli/vendor_filament_id_admission.rs"]
mod vendor_filament_id_admission;
#[path = "load_settings_cli/vendor_from_key_case.rs"]
mod vendor_from_key_case;
#[path = "load_settings_cli/vendor_include_key_case.rs"]
mod vendor_include_key_case;
#[path = "load_settings_cli/vendor_index_duplicate_keys.rs"]
mod vendor_index_duplicate_keys;
#[path = "load_settings_cli/vendor_inherits_install_order.rs"]
mod vendor_inherits_install_order;
#[path = "load_settings_cli/vendor_inherits_key_case.rs"]
mod vendor_inherits_key_case;
#[path = "load_settings_cli/vendor_instantiation_key_case.rs"]
mod vendor_instantiation_key_case;
#[path = "load_settings_cli/vendor_name_key_case.rs"]
mod vendor_name_key_case;
#[path = "load_settings_cli/vendor_nameless_include.rs"]
mod vendor_nameless_include;
#[path = "load_settings_cli/vendor_preset_fixture.rs"]
mod vendor_preset_fixture;
#[path = "load_settings_cli/vendor_printer_admission.rs"]
mod vendor_printer_admission;
#[path = "load_settings_cli/vendor_variant_chain.rs"]
mod vendor_variant_chain;

pub(crate) fn preset_files(directory: &Path, vendor_name: &str, printer: &str) -> Vec<String> {
    let profiles_root = crate::runner::repo_root().join("OrcaSlicer/resources/profiles");
    let profiles = crate::presets::VendorProfiles::load(&profiles_root, vendor_name).unwrap();
    let selected = crate::select_printer(&profiles, vendor_name, printer).unwrap();
    let mut paths = Vec::new();
    let mut write = |kind: &str, filename: &str, mut fields: Map<String, Value>| {
        fields.insert("type".to_owned(), Value::String(kind.to_owned()));
        fields.insert("from".to_owned(), Value::String("system".to_owned()));
        fields.insert("instantiation".to_owned(), Value::String("true".to_owned()));
        let path = directory.join(filename);
        fs::write(
            &path,
            serde_json::to_vec_pretty(&Value::Object(fields)).unwrap(),
        )
        .unwrap();
        paths.push(path.to_str().unwrap().to_owned());
    };
    write(
        "machine",
        "machine.json",
        profiles.machine(printer).unwrap(),
    );
    write(
        "process",
        "process.json",
        profiles.process(&selected.process).unwrap(),
    );
    for (index, name) in selected.filaments.iter().enumerate() {
        write(
            "filament",
            &format!("filament-{index}.json"),
            profiles.filament(name).unwrap(),
        );
    }
    paths
}

pub(crate) fn banner_normalized(bytes: &[u8]) -> Vec<u8> {
    bytes
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.starts_with(b"; generated by "))
        .fold(Vec::new(), |mut acc, line| {
            acc.extend_from_slice(line);
            acc.push(b'\n');
            acc
        })
}

#[tokio::test]
async fn load_settings_cli_ender3_whole_file() {
    compare_ender3(|_| {}, &[]);
}

#[tokio::test]
async fn load_settings_cli_ender3_preserves_string_elements() {
    // Config.hpp:1225–1229 decodes the scalar wire before slot assignment.
    compare_ender3(
        |path| {
            let mut filament: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
            filament["default_filament_colour"] = r#""""#.into();
            filament["filament_notes"] = r#""PLA with \"quotes\"""#.into();
            fs::write(path, serde_json::to_vec_pretty(&filament).unwrap()).unwrap();
        },
        &[
            r#"; default_filament_colour = """#,
            r#"; filament_notes = "PLA with \"quotes\"""#,
        ],
    );
}

fn compare_ender3(edit_filament: impl FnOnce(&Path), expected_lines: &[&str]) {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let directory = tempfile::Builder::new()
        .prefix("load-settings-cli-ender3-")
        .tempdir()
        .unwrap()
        .keep();
    let presets = preset_files(&directory, "Creality", "Creality Ender-3 0.4 nozzle");
    let machine_process = format!("{};{}", presets[0], presets[1]);
    edit_filament(Path::new(&presets[2]));
    let filaments = presets[2..].join(";");
    fs::write(
        directory.join("cube10.stl"),
        // Identical pre-positioned STL for both slicers (bed-center shift;
        // `--arrange 0` keeps the model's own coordinates — the arrange
        // port is a deferred upstream slice, same convention as
        // runner/profile_entry.rs). Raw cube10 sits outside Ender-3's bed
        // and Native would reject it with CLI_NO_SUITABLE_OBJECTS (-50,
        // Utils.hpp:52).
        crate::runner::placed_cube(
            &fs::read(crate::runner::repo_root().join("tests/parity/cube10.stl")).unwrap(),
        ),
    )
    .unwrap();

    // Runtime Native with the documented CLI shape
    // (`PrintConfig.cpp:10890-10901`): `--load-settings "m;p"`
    // `--load-filaments "f0"`. `--arrange 0` pins both slicers to the
    // model's own coordinates (the arrange port is a deferred upstream
    // slice; same convention as runner/profile_entry.rs:165).
    stages_run(
        &runner,
        &directory,
        &[
            "--slice",
            "0",
            "--load-settings",
            &machine_process,
            "--load-filaments",
            &filaments,
            "--arrange",
            "0",
            "--outputdir",
            "native-output",
            "cube10.stl",
        ],
    );
    let native = fs::read(directory.join("native-output/plate_1.gcode")).unwrap();

    // Same argv against the ares CLI binary.
    let output = crate::runner::application::cli_command()
        .current_dir(&directory)
        .args([
            "slice",
            "--load-settings",
            &machine_process,
            "--load-filaments",
            &filaments,
            "-o",
            "ares.gcode",
            "cube10.stl",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "ares rejected the native --load-settings/--load-filaments argv:\n{}",
        String::from_utf8_lossy(&output.stderr),
    );
    let ares = fs::read(directory.join("ares.gcode")).unwrap();
    for expected in expected_lines {
        assert!(
            native
                .split(|byte| *byte == b'\n')
                .any(|line| line == expected.as_bytes()),
            "Native did not emit {expected:?}; artifacts {}",
            directory.display(),
        );
    }

    assert_eq!(
        banner_normalized(&native),
        banner_normalized(&ares),
        "same-argv whole-file divergence; artifacts {}",
        directory.display(),
    );
}

pub(crate) fn stages_run(runner: &crate::runner::OrcaRunner, directory: &Path, args: &[&str]) {
    crate::runner::stages::run(
        runner.bin(),
        args.iter().map(|arg| arg.to_string()),
        crate::runner::stages::Stage::Slice,
        directory,
    )
    .unwrap();
}
