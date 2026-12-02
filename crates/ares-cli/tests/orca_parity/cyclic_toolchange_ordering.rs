use std::io::Cursor;

use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const PROJECT: &[u8] =
    include_bytes!("../../../../tests/parity/type2-tower-entry-z/j1-two-tools.3mf");
const ASCENDING: &[&str] = &["coral.stl", "azure.stl"];
const DESCENDING: &[&str] = &["azure.stl", "coral.stl"];
const AUTHORED: &str = " 2 , 2, 2x, 0, 3";

fn project(overrides: Value) -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut dest = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut file = source.by_index(index).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_reader(&mut file).unwrap();
            settings
                .as_object_mut()
                .unwrap()
                .extend(overrides.as_object().unwrap().clone());
            dest.start_file(file.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            serde_json::to_writer(&mut dest, &settings).unwrap();
        } else {
            dest.raw_copy_file(file).unwrap();
        }
    }
    dest.finish().unwrap().into_inner()
}

fn objects_at_layer(gcode: &str, index: usize) -> Vec<&str> {
    let mut objects = Vec::new();
    let mut layer = None;
    for line in gcode.lines() {
        if let Some((number, _)) = line
            .strip_prefix("; layer ")
            .and_then(|text| text.split_once(" at "))
        {
            layer = Some(number.parse::<usize>().unwrap());
        }
        if layer == Some(index)
            && let Some((name, _)) = line
                .strip_prefix("; printing object ")
                .and_then(|text| text.split_once(" id:"))
            && objects.last() != Some(&name)
        {
            objects.push(name);
        }
    }
    objects
}

fn check(name: &str, settings: Value, layer: usize, objects: &[&str], changes: Option<usize>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, &project(settings), &format!("cyclic-j1-{name}-"));
    assert_eq!(objects_at_layer(&case.native, layer), objects);
    if let Some(changes) = changes {
        assert_eq!(
            case.native.matches("\n; CP TOOLCHANGE START\n").count(),
            changes
        );
    }
    case.compare(GenerationMetadata::default());
}

#[test]
fn cyclic_toolchange_default_control() {
    check(
        "default",
        json!({"toolchange_ordering": "default"}),
        1,
        &["coral.stl"],
        Some(30),
    );
}

#[test]
fn cyclic_toolchange_orders_later_layers_by_filament_id() {
    check(
        "ascending",
        json!({"toolchange_ordering": "cyclic"}),
        1,
        ASCENDING,
        Some(60),
    );
}

#[test]
fn cyclic_toolchange_uses_partial_authored_order() {
    check(
        "authored",
        json!({"toolchange_ordering": "cyclic", "toolchange_cyclic_order": AUTHORED}),
        2,
        DESCENDING,
        None,
    );
}

#[test]
fn cyclic_toolchange_can_override_first_layer_order() {
    check(
        "first-layer",
        json!({"toolchange_ordering": "cyclic", "toolchange_cyclic_order": AUTHORED, "toolchange_cyclic_first_layer": "1"}),
        0,
        &["coral.stl"],
        None,
    );
}

#[test]
fn cyclic_toolchange_yields_to_custom_layer_range() {
    check(
        "custom",
        json!({"toolchange_ordering": "cyclic", "other_layers_sequence_choice": "Customize", "other_layers_print_sequence_nums": "1", "other_layers_print_sequence": ["3", "3", "2", "1"]}),
        2,
        // Azure keeps its open object marker from the preceding layer.
        &["coral.stl"],
        Some(58),
    );
}
