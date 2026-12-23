//! The WASM coordinate arguments (`setPosition`, `setScale`, `setSize`, `scaleAndSize`,
//! `positionFields`) match the core edits and saved project
//! (`docs/architecture/2026-12-23-plater-object-coordinates.md`).

use std::f64::consts::FRAC_PI_4;

use ares_core::{
    ConfigOverrides, CoordinateType, PlaterSession as CoreSession, PositionEdit, ScaleEdit,
};
use ares_wasm::PlaterSession as WasmSession;

use super::{SINGLE, assert_plate_like_native, load};
use crate::runner::repo_root;

fn wasm_load() -> WasmSession {
    let input = std::fs::read(repo_root().join(SINGLE)).unwrap();
    WasmSession::from_bytes(input, "cube.3mf".to_owned()).unwrap()
}

fn expect<T, E>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(_) => panic!("wasm binding returned an error"),
    }
}

fn saved_core(session: &CoreSession) -> Vec<u8> {
    session.save_project(&ConfigOverrides::default()).unwrap()
}

#[test]
fn web_object_coordinate_bindings_match_core_and_native() {
    let mut core = load(SINGLE);
    let mut wasm = wasm_load();
    core.rotate_instance(0, 0, [0.0, 0.0, FRAC_PI_4]).unwrap();
    expect(wasm.rotate(0, 0, vec![0.0, 0.0, FRAC_PI_4]));

    assert_eq!(
        expect(wasm.position_fields(0, 0, "object")),
        vec![0.0, 0.0, 0.0]
    );
    assert_eq!(
        expect(wasm.position_fields(0, 0, "world")),
        vec![110.0, 110.0, 5.0]
    );
    assert!(wasm.position_fields(0, 0, "local").is_err());

    expect(wasm.set_position(0, 0, r#"{"axis":0,"value":10}"#, "object"));
    core.set_instance_position(
        0,
        0,
        PositionEdit {
            axis: 0,
            value: 10.0,
        },
        CoordinateType::Object,
    )
    .unwrap();
    assert_eq!(saved_core(&core), expect(wasm.save_project(None)));

    let core_fields = core.scale_and_size(0, 0, CoordinateType::Object).unwrap();
    let wasm_fields = expect(wasm.scale_and_size(0, 0, "object"));
    assert_eq!(&wasm_fields[..3], &core_fields.0);
    assert_eq!(&wasm_fields[3..], &core_fields.1);

    let edit = r#"{"axis":0,"value":12,"uniform":false}"#;
    expect(wasm.set_size(0, 0, edit, "object"));
    core.set_size(
        0,
        0,
        ScaleEdit {
            axis: 0,
            value: 12.0,
            uniform: false,
        },
        CoordinateType::Object,
    )
    .unwrap();
    assert_eq!(saved_core(&core), expect(wasm.save_project(None)));

    let scale = r#"{"axis":1,"value":120,"uniform":false}"#;
    expect(wasm.set_scale(0, 0, scale, "object"));
    core.set_scale(
        0,
        0,
        ScaleEdit {
            axis: 1,
            value: 120.0,
            uniform: false,
        },
        CoordinateType::Object,
    )
    .unwrap();
    assert_eq!(saved_core(&core), expect(wasm.save_project(None)));
    assert_plate_like_native("web-object-coordinates", &core, 1);
}
