//! `GCode.cpp:6957-6964`: from the second layer on, `by_first_filament` heats the
//! bed for the filament that starts that layer (`:6650`), not for filament 1.

use std::io::Cursor;

use ares_core::GenerationMetadata;
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const TWO_OBJECTS: &[u8] =
    include_bytes!("../../../../tests/parity/bbl-type1-tower/two-categories.3mf");
const THREE_FILAMENTS: &[u8] = include_bytes!(
    "../../../../tests/parity/by-object-filament-header/ordinary-by-layer-tower.3mf"
);
const SUPPORT: &[u8] = include_bytes!(
    "../../../../tests/parity/validation/skirt_wipe_tower_flush/skirt-flush-support.3mf"
);
const BY_OBJECT: &[u8] =
    include_bytes!("../../../../tests/parity/sequential-incoming-tool-prime/two-boxes.3mf");
const BY_OBJECT_TWO_HEADS: &[u8] =
    include_bytes!("../../../../tests/parity/filament-group-sequential/incoming-tool.3mf");
const IDEX_PRIMARY: &[u8] = include_bytes!(
    "../../../../tests/parity/imex-plate-routing/idex-primary-two-colours-standard.3mf"
);
const IQEX_COPY: &[u8] = include_bytes!(
    "../../../../tests/parity/imex-plate-routing/whole-file/iqex-multicolor-copy-standard.3mf"
);

const FIRST: &str = "by_first_filament";
const HIGHEST: &str = "by_highest_temp";
const INITIAL: [&str; 4] = ["55", "45", "40", "35"];
const OTHER: [&str; 4] = ["60", "70", "65", "50"];

#[test]
fn only_the_second_filament_printed() {
    compare(TWO_OBJECTS, FIRST, 2, Some("2"), json!({}));
}

#[test]
fn second_layer_starts_with_the_other_filament() {
    for tower in ["1", "0"] {
        compare(
            TWO_OBJECTS,
            FIRST,
            2,
            None,
            json!({"enable_prime_tower": tower}),
        );
    }
}

#[test]
fn prime_tower_with_three_filaments() {
    compare(THREE_FILAMENTS, FIRST, 3, None, json!({}));
}

#[test]
fn objects_printed_one_by_one_start_with_their_own_filament() {
    compare(BY_OBJECT, FIRST, 2, None, json!({}));
    compare(BY_OBJECT_TWO_HEADS, FIRST, 2, None, json!({}));
}

#[test]
fn support_and_raft_of_the_other_filament() {
    compare(SUPPORT, FIRST, 2, Some("1"), other_support(0));
    compare(THREE_FILAMENTS, FIRST, 3, Some("1"), other_support(2));
}

#[test]
fn idex_and_iqex_heads() {
    compare(IDEX_PRIMARY, FIRST, 2, None, json!({}));
    compare(IQEX_COPY, FIRST, 4, None, json!({}));
}

/// `ConfigOptionVector::get_at` falls back to the first value.
#[test]
fn filament_past_the_temperature_list_uses_the_first_value() {
    compare(TWO_OBJECTS, FIRST, 1, None, json!({}));
    compare(THREE_FILAMENTS, FIRST, 2, Some("3"), json!({}));
}

#[test]
fn highest_temperature_does_not_depend_on_the_order() {
    compare(TWO_OBJECTS, HIGHEST, 2, Some("2"), json!({}));
    compare(TWO_OBJECTS, HIGHEST, 2, None, json!({}));
    compare(THREE_FILAMENTS, HIGHEST, 3, Some("1"), other_support(2));
    compare(BY_OBJECT, HIGHEST, 2, None, json!({}));
}

fn other_support(raft_layers: usize) -> Value {
    json!({
        "raft_layers": raft_layers.to_string(),
        "support_filament": "2",
        "support_interface_filament": "2",
    })
}

/// Compares the complete G-code with `values` bed temperatures per plate type
/// and, if given, every object on filament `extruder`.
fn compare(base: &[u8], formula: &str, values: usize, extruder: Option<&str>, options: Value) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = project(base, extruder, |settings| {
        for (key, value) in settings.iter_mut() {
            if key.ends_with("_plate_temp_initial_layer") {
                *value = json!(INITIAL[..values]);
            } else if key.ends_with("_plate_temp") {
                *value = json!(OTHER[..values]);
            }
        }
        settings.insert("bed_temperature_formula".to_owned(), json!(formula));
        settings.extend(options.as_object().unwrap().clone());
    });
    NativeCase::slice_live(&runner, &project, "second-layer-bed-")
        .compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

fn project(
    base: &[u8],
    extruder: Option<&str>,
    edit: impl Fn(&mut serde_json::Map<String, Value>),
) -> Vec<u8> {
    let extruder_entry = regex::Regex::new(r#"key="extruder" value="\d+""#).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let bytes = match (name.as_str(), extruder) {
            ("Metadata/project_settings.config", _) => {
                let mut settings: Value = serde_json::from_reader(entry).unwrap();
                edit(settings.as_object_mut().unwrap());
                serde_json::to_vec(&settings).unwrap()
            }
            ("Metadata/model_settings.config", Some(extruder)) => {
                let text = std::io::read_to_string(entry).unwrap();
                extruder_entry
                    .replace_all(&text, format!(r#"key="extruder" value="{extruder}""#))
                    .into_owned()
                    .into_bytes()
            }
            _ => {
                output.raw_copy_file(entry).unwrap();
                continue;
            }
        };
        output
            .start_file(&name, SimpleFileOptions::DEFAULT)
            .unwrap();
        std::io::Write::write_all(&mut output, &bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}
