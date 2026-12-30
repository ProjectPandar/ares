//! Native-backed comparisons for the wasm adapter bindings added for the
//! web plater wiring (`docs/architecture/2026-12-22-web-plater-ops-bindings.md`):
//! `alignParts`, `distributeParts`, `fillBedWithCopies` and
//! `fillBedWithInstances` map argument codes onto `PlaterSession` parts/fill-bed
//! operations. The adapter's exported project is compared with a core session
//! edit and sliced by Native.

use ares_core::CoordinateType;
use ares_core::plater::{
    AlignParent, AlignType, DistributeType, PartsAlign, PartsDistribute, PartsSelectionMode,
};
use ares_core::{ConfigOverrides, PlaterSession as CoreSession};
use ares_wasm::PlaterSession as WasmSession;

use super::{SINGLE, assert_oracle_like_native, assert_plate_like_native, rewrite_archive};
use crate::runner::repo_root;

const DISCONNECTED: &str = "tests/parity/planar-cut/split-disconnected.3mf";
const MODEL: &str = "3D/3dmodel.model";
const PROJECT: &str = "Metadata/project_settings.config";
const SETTINGS: &str = r#"{"distance":0,"enableRotation":false,"allowMultiMaterialsOnSamePlate":true,"avoidExtrusionCaliRegion":false,"alignToYAxis":false}"#;

fn attribute<'a>(element: &'a str, name: &str) -> &'a str {
    let start = element.find(&format!("{name}=\"")).unwrap() + name.len() + 2;
    &element[start..start + element[start..].find('"').unwrap()]
}

fn parts_input() -> Vec<u8> {
    let offsets = [[0.0, 0.0, 0.0], [-5.0, 20.0, 8.0], [10.0, 40.0, 4.0]];
    let input = std::fs::read(repo_root().join(DISCONNECTED)).unwrap();
    rewrite_archive(&input, |name, text| {
        if name != "3D/Objects/cut-prism.stl_1.model" {
            return None;
        }
        let mut vertex = 0usize;
        let mut edited = String::new();
        for line in text.split_inclusive('\n') {
            if !line.trim_start().starts_with("<vertex ") {
                edited.push_str(line);
                continue;
            }
            let offset = offsets[vertex / 8];
            vertex += 1;
            let x = attribute(line, "x").parse::<f64>().unwrap() + offset[0];
            let y = attribute(line, "y").parse::<f64>().unwrap() + offset[1];
            let z = attribute(line, "z").parse::<f64>().unwrap() + offset[2];
            let indent = &line[..line.find("<vertex ").unwrap()];
            edited.push_str(&format!("{indent}<vertex x=\"{x}\" y=\"{y}\" z=\"{z}\" />"));
            if line.ends_with('\n') {
                edited.push('\n');
            }
        }
        assert_eq!(vertex, 24, "fixture has three 8-vertex prisms");
        Some(edited)
    })
}

fn small_bed() -> Vec<u8> {
    let input = std::fs::read(repo_root().join(SINGLE)).unwrap();
    rewrite_archive(&input, |name, text| {
        if name == MODEL {
            let from = "transform=\"1 0 0 0 1 0 0 0 1 110 110 5\"";
            let to = "transform=\"1 0 0 0 1 0 0 0 1 30 30 5\"";
            assert!(text.contains(from), "fixture build item changed");
            Some(text.replace(from, to))
        } else if name == PROJECT {
            let from = "\t\t\"0x0\",\n\t\t\"220x0\",\n\t\t\"220x220\",\n\t\t\"0x220\"";
            let to = "\t\t\"0x0\",\n\t\t\"60x0\",\n\t\t\"60x60\",\n\t\t\"0x60\"";
            assert!(text.contains(from), "fixture printable area changed");
            Some(text.replace(from, to))
        } else {
            None
        }
    })
}

fn expect<T, E>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(_) => panic!("wasm binding returned an error"),
    }
}

fn split_parts(session: &mut CoreSession) {
    session.split_to_parts(0, 0).unwrap();
}

fn wasm_split_parts(session: &mut WasmSession) {
    expect(session.split_to_parts(0, 0, None));
}

fn offsets(session: &CoreSession) -> Vec<[f64; 3]> {
    session.project().objects()[0]
        .volumes()
        .iter()
        .map(|volume| {
            let matrix = volume.transform().to_column_major();
            [matrix[12], matrix[13], matrix[14]]
        })
        .collect()
}

fn assert_saved_equal(core: &CoreSession, wasm: &WasmSession) -> Vec<u8> {
    let core_saved = core.save_project(&ConfigOverrides::default()).unwrap();
    let wasm_saved = expect(wasm.save_project(None, None, None));
    assert_eq!(
        wasm_saved, core_saved,
        "wasm adapter project diverged from core"
    );
    wasm_saved
}

#[test]
fn web_align_parts_binding_like_native() {
    let input = parts_input();
    let mut core = CoreSession::load(input.clone()).unwrap();
    let mut wasm = WasmSession::from_bytes(input, "parts.3mf".to_owned()).unwrap();
    split_parts(&mut core);
    wasm_split_parts(&mut wasm);
    core.align_parts(
        (0, 0),
        &[0, 1],
        PartsSelectionMode::Volume,
        PartsAlign {
            align_type: AlignType::XCenter,
            parent: AlignParent::Selection,
            coordinates: CoordinateType::World,
        },
    )
    .unwrap();
    assert!(
        wasm.align_parts(
            0,
            0,
            r#"{"volumes":[0,1],"mode":2,"alignType":4,"parent":0,"coordinates":"world"}"#
        )
        .is_err()
    );
    assert!(
        wasm.align_parts(
            0,
            0,
            r#"{"volumes":[0,1],"mode":1,"alignType":9,"parent":0,"coordinates":"world"}"#
        )
        .is_err()
    );
    assert!(
        wasm.align_parts(
            0,
            0,
            r#"{"volumes":[0,1],"mode":1,"alignType":4,"parent":2,"coordinates":"world"}"#
        )
        .is_err()
    );
    assert!(
        wasm.align_parts(
            0,
            0,
            r#"{"volumes":[0],"mode":1,"alignType":4,"parent":0,"coordinates":"world"}"#
        )
        .is_err()
    );
    expect(wasm.align_parts(
        0,
        0,
        r#"{"volumes":[0,1],"mode":1,"alignType":4,"parent":0,"coordinates":"world"}"#,
    ));
    assert_eq!(
        offsets(&core),
        vec![[-17.5, -20.0, -4.0], [-17.5, 0.0, 4.0], [25.0, 20.0, 0.0]]
    );
    let oracle = assert_saved_equal(&core, &wasm);
    assert_oracle_like_native("web-align-parts-center", &mut core, oracle, 1);
}

#[test]
fn web_align_parts_parent_binding_like_native() {
    let input = parts_input();
    let mut core = CoreSession::load(input.clone()).unwrap();
    let mut wasm = WasmSession::from_bytes(input, "parts.3mf".to_owned()).unwrap();
    split_parts(&mut core);
    wasm_split_parts(&mut wasm);
    core.align_parts(
        (0, 0),
        &[1, 2],
        PartsSelectionMode::Volume,
        PartsAlign {
            align_type: AlignType::XMin,
            parent: AlignParent::Plate,
            coordinates: CoordinateType::World,
        },
    )
    .unwrap();
    expect(wasm.align_parts(
        0,
        0,
        r#"{"volumes":[1,2],"mode":1,"alignType":2,"parent":1,"coordinates":"world"}"#,
    ));
    let oracle = assert_saved_equal(&core, &wasm);
    assert_oracle_like_native("web-align-parts-parent", &mut core, oracle, 1);
}

#[test]
fn web_distribute_parts_binding_like_native() {
    let input = parts_input();
    let mut core = CoreSession::load(input.clone()).unwrap();
    let mut wasm = WasmSession::from_bytes(input, "parts.3mf".to_owned()).unwrap();
    split_parts(&mut core);
    wasm_split_parts(&mut wasm);
    core.distribute_parts(
        (0, 0),
        &[0, 1, 2],
        PartsSelectionMode::Volume,
        PartsDistribute {
            distribute_type: DistributeType::X,
            coordinates: CoordinateType::World,
        },
    )
    .unwrap();
    assert!(
        wasm.distribute_parts(
            0,
            0,
            r#"{"volumes":[0,1],"mode":1,"distributeType":0,"coordinates":"world"}"#
        )
        .is_err()
    );
    assert!(
        wasm.distribute_parts(
            0,
            0,
            r#"{"volumes":[0,1,2],"mode":1,"distributeType":9,"coordinates":"world"}"#
        )
        .is_err()
    );
    expect(wasm.distribute_parts(
        0,
        0,
        r#"{"volumes":[0,1,2],"mode":1,"distributeType":0,"coordinates":"world"}"#,
    ));
    assert_eq!(
        offsets(&core),
        vec![[-25.0, -20.0, -4.0], [0.0, 0.0, 4.0], [25.0, 20.0, 0.0]]
    );
    let oracle = assert_saved_equal(&core, &wasm);
    assert_oracle_like_native("web-distribute-parts-x", &mut core, oracle, 1);
}

#[test]
fn web_fill_bed_with_instances_binding_like_native() {
    let input = small_bed();
    let mut core = CoreSession::load(input.clone()).unwrap();
    let mut wasm = WasmSession::from_bytes(input, "fill.3mf".to_owned()).unwrap();
    let core_count = core
        .fill_bed_with_instances(
            (0, 0),
            ares_core::ArrangeSettings {
                distance: 0.0,
                enable_rotation: false,
                allow_multi_materials_on_same_plate: true,
                avoid_extrusion_cali_region: false,
                align_to_y_axis: false,
            },
        )
        .unwrap();
    assert!(wasm.fill_bed_with_instances(0, 0, "{").is_err());
    assert!(wasm.fill_bed_with_instances(9, 0, SETTINGS).is_err());
    let wasm_count = expect(wasm.fill_bed_with_instances(0, 0, SETTINGS));
    assert_eq!(wasm_count, 15);
    assert_eq!(usize::try_from(wasm_count).unwrap(), core_count);
    let oracle = assert_saved_equal(&core, &wasm);
    assert_plate_like_native("web-fill-bed-instances", &mut core, 1);
    assert_oracle_like_native("web-fill-bed-instances-save", &mut core, oracle, 1);
}

#[test]
fn web_fill_bed_with_copies_binding_like_native() {
    let input = small_bed();
    let mut core = CoreSession::load(input.clone()).unwrap();
    let mut wasm = WasmSession::from_bytes(input, "fill.3mf".to_owned()).unwrap();
    let core_count = core
        .fill_bed_with_copies(
            (0, 0),
            ares_core::ArrangeSettings {
                distance: 0.0,
                enable_rotation: false,
                allow_multi_materials_on_same_plate: true,
                avoid_extrusion_cali_region: false,
                align_to_y_axis: false,
            },
        )
        .unwrap();
    assert!(wasm.fill_bed_with_copies(0, 0, "{").is_err());
    assert!(wasm.fill_bed_with_copies(9, 0, SETTINGS).is_err());
    let wasm_count = expect(wasm.fill_bed_with_copies(0, 0, SETTINGS));
    assert_eq!(wasm_count, 15);
    assert_eq!(usize::try_from(wasm_count).unwrap(), core_count);
    let oracle = assert_saved_equal(&core, &wasm);
    assert_oracle_like_native("web-fill-bed-copies", &mut core, oracle, 1);
}
