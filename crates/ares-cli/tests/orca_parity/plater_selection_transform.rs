//! The one selection transform entry point (TODO 749 slice 1): `Selection::translate` /
//! `rotate` / `scale_and_translate` for all selection types, against transforms saved by the
//! original 2.5.5 window (`tests/parity/plater-selection/reference.json`, `multi-selection.3mf`).
//! The reference table has five selections times move (10, 5, 0), rotate 30° about Z, rotate
//! 20° about X and uniform scale 150 %.

use std::f64::consts::PI;

use ares_core::{
    ConfigOverrides, CoordinateType, PlaterSession, SelectionFrame, SelectionKey, SelectionMode,
    SelectionOperation, Transform3d,
};
use ares_wasm::PlaterSession as WasmSession;

use super::load;
use crate::runner::repo_root;

const FIXTURE: &str = "tests/parity/plater-selection/multi-selection.3mf";
const REFERENCE: &str = "tests/parity/plater-selection/reference.json";

fn object_index(session: &PlaterSession, name: &str) -> usize {
    session
        .project()
        .objects()
        .iter()
        .position(|object| object.name() == name)
        .unwrap_or_else(|| panic!("fixture has no object {name}"))
}

fn key(session: &PlaterSession, object: &str, volume: usize, instance: usize) -> SelectionKey {
    SelectionKey {
        object: object_index(session, object),
        volume,
        instance,
    }
}

fn selection(session: &PlaterSession, case: &str) -> (SelectionMode, Vec<SelectionKey>) {
    match case {
        "two-objects" => (
            SelectionMode::Instance,
            vec![key(session, "Mirror", 0, 0), key(session, "Sunk", 0, 0)],
        ),
        "two-copies" => (
            SelectionMode::Instance,
            vec![key(session, "Triple", 0, 0), key(session, "Triple", 0, 1)],
        ),
        "whole-two-copies" => (
            SelectionMode::Instance,
            vec![key(session, "Pair", 0, 0), key(session, "Pair", 0, 1)],
        ),
        "two-parts" => (
            SelectionMode::Volume,
            vec![key(session, "Parts", 0, 0), key(session, "Parts", 1, 0)],
        ),
        "part-modifier" => (
            SelectionMode::Volume,
            vec![
                key(session, "Modifier", 0, 0),
                key(session, "Modifier", 2, 0),
            ],
        ),
        other => panic!("unknown selection {other}"),
    }
}

fn operation(name: &str) -> SelectionOperation {
    match name {
        "move" => SelectionOperation::Translate {
            displacement: [10.0, 5.0, 0.0],
            coordinates: CoordinateType::World,
        },
        "rotate-z" => SelectionOperation::Rotate {
            radians: [0.0, 0.0, 30.0 * PI / 180.0],
        },
        "rotate-x" => SelectionOperation::Rotate {
            radians: [20.0 * PI / 180.0, 0.0, 0.0],
        },
        "scale" => SelectionOperation::Scale {
            factor: [1.5; 3],
            coordinates: CoordinateType::World,
            absolute: false,
        },
        other => panic!("unknown operation {other}"),
    }
}

fn operation_json(name: &str) -> String {
    match name {
        "move" => r#"{"kind":"translate","displacement":[10,5,0],"coordinates":"world"}"#.into(),
        "rotate-z" => format!(
            r#"{{"kind":"rotate","radians":[0,0,{}]}}"#,
            30.0 * PI / 180.0
        ),
        "rotate-x" => format!(
            r#"{{"kind":"rotate","radians":[{},0,0]}}"#,
            20.0 * PI / 180.0
        ),
        "scale" => r#"{"kind":"scale","factor":[1.5,1.5,1.5],"coordinates":"world"}"#.into(),
        other => panic!("unknown operation {other}"),
    }
}

fn maximum_difference(actual: Transform3d, expected: Transform3d) -> f64 {
    actual
        .to_column_major()
        .into_iter()
        .zip(expected.to_column_major())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max)
}

fn assert_reference_entry(
    case: &str,
    op: &str,
    expected: &serde_json::Value,
) -> Result<(), String> {
    let mut session = load(FIXTURE);
    let (mode, keys) = selection(&session, case);
    session
        .transform_selection(mode, &keys, operation(op), SelectionFrame::Prepare)
        .map_err(|error| format!("{case}-{op}: {error}"))?;
    let mut worst = 0.0_f64;
    for (object_index, object) in session.project().objects().iter().enumerate() {
        let name = object.name();
        let expected_instances = expected["instances"][name]
            .as_array()
            .unwrap_or_else(|| panic!("{case}-{op}: no instances for {name}"));
        for (instance, raw) in expected_instances.iter().enumerate() {
            let want = Transform3d::parse_3mf(raw.as_str().unwrap()).unwrap();
            let got = session.instance_transform(object_index, instance).unwrap();
            let diff = maximum_difference(got, want);
            worst = worst.max(diff);
            if diff > 1e-5 {
                return Err(format!(
                    "{case}-{op}: {name}[{instance}] instance {got:?} != {want:?} (max {diff:e})"
                ));
            }
        }
        let expected_volumes = expected["volumes"][name]
            .as_array()
            .unwrap_or_else(|| panic!("{case}-{op}: no volumes for {name}"));
        for (volume, raw) in expected_volumes.iter().enumerate() {
            let want = Transform3d::parse_3mf(raw.as_str().unwrap()).unwrap();
            let got = object.volumes()[volume].transform();
            let diff = maximum_difference(got, want);
            worst = worst.max(diff);
            if diff > 1e-5 {
                return Err(format!(
                    "{case}-{op}: {name}[{volume}] volume {got:?} != {want:?} (max {diff:e})"
                ));
            }
        }
    }
    println!("{case}-{op}: max difference {worst:e}");
    Ok(())
}

fn wasm_session() -> WasmSession {
    let input = std::fs::read(repo_root().join(FIXTURE)).unwrap();
    match WasmSession::from_bytes(input, "multi-selection.3mf".to_owned()) {
        Ok(session) => session,
        Err(_) => panic!("wasm load failed"),
    }
}

fn expect<T, E>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(_) => panic!("wasm binding returned an error"),
    }
}

#[test]
fn selection_transform_reference_table_matches_native() {
    let reference: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(repo_root().join(REFERENCE)).unwrap())
            .unwrap();
    let cases = [
        "two-objects",
        "two-copies",
        "whole-two-copies",
        "two-parts",
        "part-modifier",
    ];
    let operations = ["move", "rotate-z", "rotate-x", "scale"];
    let mut failures = Vec::new();
    for case in cases {
        for op in operations {
            let entry = format!("{case}-{op}");
            let expected = reference
                .get(&entry)
                .unwrap_or_else(|| panic!("reference table is missing {entry}"));
            if let Err(error) = assert_reference_entry(case, op, expected) {
                failures.push(error);
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn wasm_selection_transform_matches_core_and_native_reference() {
    let reference: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(repo_root().join(REFERENCE)).unwrap())
            .unwrap();
    let cases = [
        "two-objects",
        "two-copies",
        "whole-two-copies",
        "two-parts",
        "part-modifier",
    ];
    let operations = ["move", "rotate-z", "rotate-x", "scale"];
    for case in cases {
        for op in operations {
            let entry = format!("{case}-{op}");
            let expected = reference
                .get(&entry)
                .unwrap_or_else(|| panic!("reference table is missing {entry}"));
            let mut core = load(FIXTURE);
            let (mode, keys) = selection(&core, case);
            core.transform_selection(mode, &keys, operation(op), SelectionFrame::Prepare)
                .unwrap();
            assert_reference_entry(case, op, expected).unwrap();

            let mut wasm = wasm_session();
            let flat: Vec<u32> = keys
                .iter()
                .flat_map(|key| [key.object as u32, key.volume as u32, key.instance as u32])
                .collect();
            expect(wasm.transform_selection(
                if mode == SelectionMode::Instance {
                    "instance"
                } else {
                    "volume"
                },
                flat,
                &operation_json(op),
                None,
            ));
            let core_saved = core
                .save_project_with_pictures(&ConfigOverrides::default(), None)
                .unwrap();
            let wasm_saved = expect(wasm.save_project(None, None, None));
            assert!(
                core_saved == wasm_saved,
                "{entry}: saved project differs ({} vs {} bytes)",
                core_saved.len(),
                wasm_saved.len()
            );
        }
    }
}
