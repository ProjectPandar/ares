//! IMEX preview marker plan (`GCodeViewer.cpp:1976-2182`): the carriage filament slots resolved
//! from the plate head map and the effective physical extruder map.
use std::collections::BTreeMap;

use ares_core::arrangement::imex::BoundingBoxf;
use ares_core::arrangement::imex_zones::{
    ImexMarkerInput, ImexMarkerPlan, resolve_imex_marker_plan,
};
use ares_core::{DynamicPrintConfig, OrcaInt, PlaterSession};

const BED: BoundingBoxf = BoundingBoxf {
    min: [10.0, 0.0],
    max: [410.0, 400.0],
};

fn config() -> DynamicPrintConfig {
    let mut cfg = DynamicPrintConfig::full_print_config();
    for (key, value) in [
        ("is_imex", "1"),
        ("imex_gantry_count", "1"),
        ("imex_tools_per_gantry", "2"),
        ("imex_tool_layout", "front-left"),
        ("imex_mode_names", "primary;copy;mirror"),
        ("imex_mode_active_tools", "0:P;0:P,1:C;0:P,1:M"),
        ("imex_nozzle_clearance_x", "40"),
        ("imex_nozzle_clearance_y", "30"),
    ] {
        cfg.set_deserialize_strict(key, value).unwrap();
    }
    cfg
}

fn plan(map: &BTreeMap<i32, i32>, pem: &[OrcaInt]) -> ImexMarkerPlan {
    let cfg = config();
    resolve_imex_marker_plan(ImexMarkerInput {
        printer_cfg: &cfg,
        mode: "copy",
        bed_extents: BED,
        plate_map: map,
        pem,
    })
}

#[test]
fn carriage_filament_slots_follow_plate_map_and_effective_routes() {
    let empty = BTreeMap::new();
    let routed = [OrcaInt(0), OrcaInt(1)];
    let p = plan(&empty, &routed);
    assert_eq!(p.pri_filament, Some(1));
    assert_eq!(p.carriages[0].filament, Some(2));

    let map = BTreeMap::from([(1, 1)]);
    let p = plan(&map, &routed);
    assert_eq!(p.carriages[0].filament, Some(1));
    assert_eq!(p.pri_filament, Some(1));

    let map = BTreeMap::from([(1, 2)]);
    assert_eq!(plan(&map, &routed).carriages[0].filament, Some(2));

    let invalid = BTreeMap::from([(1, 9)]);
    assert_eq!(plan(&invalid, &routed).carriages[0].filament, Some(2));

    let shared = [OrcaInt(0), OrcaInt(0)];
    let p = plan(&empty, &shared);
    assert_eq!(p.pri_filament, Some(1));
    assert_eq!(p.carriages[0].filament, None);

    let p = plan(&empty, &[]);
    assert_eq!(p.pri_filament, Some(1));
    assert_eq!(p.carriages[0].filament, None);
}

#[test]
fn firmware_managed_and_primary_modes_have_no_marker_carriages() {
    let mut cfg = config();
    cfg.set_deserialize_strict("imex_firmware_managed_zones", "1")
        .unwrap();
    let empty = BTreeMap::new();
    let p = resolve_imex_marker_plan(ImexMarkerInput {
        printer_cfg: &cfg,
        mode: "copy",
        bed_extents: BED,
        plate_map: &empty,
        pem: &[],
    });
    assert!(p.carriages.is_empty());
    assert_eq!(p.pri_head, -1);
    assert_eq!(p.box_wx, 0.0);

    let cfg = config();
    let p = resolve_imex_marker_plan(ImexMarkerInput {
        printer_cfg: &cfg,
        mode: "primary",
        bed_extents: BED,
        plate_map: &empty,
        pem: &[],
    });
    assert!(p.carriages.is_empty());
    assert_eq!(p.box_wx, 0.0);
}

const COPY_PROJECT: &[u8] =
    include_bytes!("../../../tests/parity/imex-plate-routing/window-single-copy.3mf");

#[test]
fn plate_query_markers_follow_mode_changes() {
    let mut session = PlaterSession::load(COPY_PROJECT.to_vec()).unwrap();
    let markers = |session: &PlaterSession| {
        session.plate_imex_modes().unwrap().plates[0]
            .markers
            .clone()
    };

    let copy = markers(&session);
    assert_eq!(copy.pri_head, 0);
    assert_eq!(copy.carriages.len(), 1);
    assert_eq!(copy.carriages[0].phys_head, 1);
    assert!(!copy.carriages[0].mirror_x);
    assert_eq!(copy.carriages[0].x_term, 200.0);

    session.set_plate_imex_mode(0, "primary").unwrap();
    let primary = markers(&session);
    assert_eq!(primary.pri_head, -1);
    assert!(primary.carriages.is_empty());
    assert_eq!(primary.box_wx, 0.0);

    session.set_plate_imex_mode(0, "mirror").unwrap();
    let mirror = markers(&session);
    assert_eq!(mirror.carriages.len(), 1);
    assert!(mirror.carriages[0].mirror_x);
    assert_eq!(mirror.carriages[0].x_term, 420.0);

    session.set_plate_imex_mode(0, "").unwrap();
    assert!(markers(&session).carriages.is_empty());
}
