//! "Fill bed with copies" / "Fill bed with instances" (`FillBedJob` and
//! `Plater::fill_bed_with_copies/instances`, `FillBedJob.cpp:41-441`,
//! `Plater.cpp:19417-19433` at v2.5.0-beta `40ecc66f`; see
//! `docs/architecture/2026-12-22-plater-fill-bed.md`). The small 60 mm bed
//! makes the automatic 1 mm spacing + skirt margin pack a 10 mm cube into a
//! deterministic 4 x 4 grid: 1 selected instance plus 15 candidates. Native
//! slices the project exported for the session.

use ares_core::{ArrangeSettings, ConfigOverrides, PlaterSession, SliceError};

use super::{SINGLE, assert_oracle_like_native, assert_plate_like_native, load, rewrite_archive};
use crate::runner::repo_root;

const MODEL: &str = "3D/3dmodel.model";
const PROJECT: &str = "Metadata/project_settings.config";
const TWO_FILAMENTS: &str = "tests/parity/print-order-as-obj-list/class-default.3mf";
const EXPECTED_TOTAL: usize = 16;
const EXPECTED_ADDED: usize = 15;

fn settings() -> ArrangeSettings {
    ArrangeSettings {
        distance: 0.0,
        enable_rotation: false,
        allow_multi_materials_on_same_plate: true,
        avoid_extrusion_cali_region: false,
        align_to_y_axis: false,
    }
}

/// `orca_cli_ender3.3mf` with a `size` mm square printable area and the cube
/// moved to `position` so it starts on the small bed.
fn small_bed(size: &str, position: &str) -> PlaterSession {
    let input = std::fs::read(repo_root().join(SINGLE)).unwrap();
    let input = rewrite_archive(&input, |name, text| {
        if name == MODEL {
            let from = "transform=\"1 0 0 0 1 0 0 0 1 110 110 5\"";
            let to = format!("transform=\"1 0 0 0 1 0 0 0 1 {position} 5\"");
            assert!(text.contains(from), "fixture build item changed");
            Some(text.replace(from, &to))
        } else if name == PROJECT {
            let from = "\t\t\"0x0\",\n\t\t\"220x0\",\n\t\t\"220x220\",\n\t\t\"0x220\"";
            let to = format!(
                "\t\t\"0x0\",\n\t\t\"{size}x0\",\n\t\t\"{size}x{size}\",\n\t\t\"0x{size}\""
            );
            assert!(text.contains(from), "fixture printable area changed");
            Some(text.replace(from, &to))
        } else {
            None
        }
    });
    PlaterSession::load(input).unwrap()
}

fn single_with_printable(value: &str) -> PlaterSession {
    let input = std::fs::read(repo_root().join(SINGLE)).unwrap();
    let input = rewrite_archive(&input, |name, text| {
        (name == MODEL).then(|| {
            assert!(
                text.contains("printable=\"1\""),
                "fixture build item changed"
            );
            text.replace("printable=\"1\"", &format!("printable=\"{value}\""))
        })
    });
    PlaterSession::load(input).unwrap()
}

/// Every instance transform's XY offset in model order, with its object and
/// instance indices.
fn positions(session: &PlaterSession) -> Vec<((usize, usize), [f64; 2])> {
    session
        .project()
        .objects()
        .iter()
        .enumerate()
        .flat_map(|(object, item)| {
            item.instances()
                .iter()
                .enumerate()
                .map(move |(instance, placed)| {
                    let matrix = placed.transform().to_column_major();
                    ((object, instance), [matrix[12], matrix[13]])
                })
        })
        .collect()
}

/// The fill placed `total` 10 mm cubes on the plate whose origin is
/// `origin`, with no overlapping pair and every center inside the bed with
/// the 5 mm cube half-size.
fn assert_grid_fill(session: &PlaterSession, origin: [f64; 2], total: usize) {
    let placed = positions(session);
    assert_eq!(placed.len(), total);
    for &(key, center) in &placed {
        let local = [center[0] - origin[0], center[1] - origin[1]];
        assert!(
            local[0] > 4.0 && local[0] < 56.0 && local[1] > 4.0 && local[1] < 56.0,
            "instance {key:?} is outside the 60 mm bed: local {local:?}"
        );
    }
    for (index, (_, first)) in placed.iter().enumerate() {
        for (_, second) in &placed[index + 1..] {
            let dx = (first[0] - second[0]).abs();
            let dy = (first[1] - second[1]).abs();
            assert!(
                dx >= 9.999 || dy >= 9.999,
                "instances overlap: {first:?} and {second:?}"
            );
        }
    }
}

#[test]
fn plater_fill_bed_with_instances_fills_the_current_plate_like_native() {
    let mut session = small_bed("60", "30 30");
    let added = session.fill_bed_with_instances((0, 0), settings()).unwrap();
    assert_eq!(added, EXPECTED_ADDED);
    let object = &session.project().objects()[0];
    assert_eq!(object.instances().len(), EXPECTED_TOTAL);
    let ids: Vec<u32> = object
        .instances()
        .iter()
        .map(|instance| instance.instance_id())
        .collect();
    let unique: std::collections::BTreeSet<_> = ids.iter().copied().collect();
    assert_eq!(unique.len(), ids.len());
    assert_eq!(session.plates()[0].instances.len(), EXPECTED_TOTAL);
    assert_grid_fill(&session, [0.0, 0.0], EXPECTED_TOTAL);
    assert_plate_like_native("fill-bed-instances", &mut session, 1);
}

#[test]
fn plater_fill_bed_with_copies_appends_named_objects_like_native() {
    let mut session = small_bed("60", "30 30");
    let source_name = session.project().objects()[0].name().to_owned();
    let added = session.fill_bed_with_copies((0, 0), settings()).unwrap();
    assert_eq!(added, EXPECTED_ADDED);
    let objects = session.project().objects();
    assert_eq!(objects.len(), EXPECTED_TOTAL);
    assert_eq!(objects[0].name(), source_name);
    assert_eq!(objects[0].instances().len(), 1);
    let prefix = format!("{source_name} ");
    let mut item_ids = std::collections::BTreeSet::new();
    let mut object_ids = std::collections::BTreeSet::new();
    for (index, object) in objects.iter().enumerate() {
        assert!(object_ids.insert(object.id()), "duplicate object id");
        if index > 0 {
            assert_eq!(object.instances().len(), 1);
            let suffix = object
                .name()
                .strip_prefix(&prefix)
                .unwrap_or_else(|| panic!("unexpected copy name {}", object.name()));
            let item_id = suffix.parse::<i32>().unwrap();
            assert!(item_ids.insert(item_id), "duplicate copy suffix {item_id}");
        }
    }
    assert_eq!(session.plates()[0].instances.len(), EXPECTED_TOTAL);
    assert_grid_fill(&session, [0.0, 0.0], EXPECTED_TOTAL);
    let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("fill-bed-copies", &mut session, oracle, 1);
}

#[test]
fn plater_fill_bed_selects_the_objects_plate_and_restores_the_stride_like_native() {
    let mut session = small_bed("60", "30 30");
    session.add_plate().unwrap();
    let stride = session.plates()[1].origin[0];
    assert!((stride - 72.0).abs() < 1e-9);
    session
        .translate_instance(0, 0, [stride, 0.0, 0.0])
        .unwrap();
    assert!(session.plates()[0].instances.is_empty());
    assert_eq!(session.plates()[1].instances, vec![(0, 0)]);
    let added = session.fill_bed_with_instances((0, 0), settings()).unwrap();
    assert_eq!(added, EXPECTED_ADDED);
    assert_eq!(session.current_plate(), 1);
    assert_eq!(session.plates()[1].instances.len(), EXPECTED_TOTAL);
    assert_grid_fill(&session, [stride, 0.0], EXPECTED_TOTAL);
    assert_plate_like_native("fill-bed-instances-plate-two", &mut session, 2);
}

#[test]
fn plater_fill_bed_follows_upstream_gates() {
    let mut session = load(SINGLE);
    assert!(matches!(
        session.fill_bed_with_copies((99, 0), settings()),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.fill_bed_with_instances((0, 5), settings()),
        Err(SliceError::InvalidInput(_))
    ));

    // No selected printable instance: `m_selected` is empty, so nothing changes.
    let mut unprintable = single_with_printable("0");
    let before = unprintable
        .instance_transform(0, 0)
        .unwrap()
        .to_column_major();
    assert_eq!(
        unprintable
            .fill_bed_with_instances((0, 0), settings())
            .unwrap(),
        0
    );
    assert_eq!(
        unprintable
            .instance_transform(0, 0)
            .unwrap()
            .to_column_major(),
        before
    );
    assert_eq!(unprintable.project().objects()[0].instances().len(), 1);

    let mut unprintable_copies = single_with_printable("0");
    assert_eq!(
        unprintable_copies
            .fill_bed_with_copies((0, 0), settings())
            .unwrap(),
        0
    );
    assert_eq!(unprintable_copies.project().objects().len(), 1);

    // A full bed has zero candidates and leaves the selected instance where it is.
    let mut full = small_bed("10", "5 5");
    let before = full.instance_transform(0, 0).unwrap().to_column_major();
    assert_eq!(full.fill_bed_with_instances((0, 0), settings()).unwrap(), 0);
    assert_eq!(
        full.instance_transform(0, 0).unwrap().to_column_major(),
        before
    );
    assert_eq!(full.project().objects()[0].instances().len(), 1);
}

/// A two-filament project on a 120 mm bed: object 0 is the fill source at
/// (80, 30), object 1 stays at (80, 80), and the prime tower sits at (1, 1).
fn tower_fill_session(compacted: bool, tower: bool) -> PlaterSession {
    let input = std::fs::read(repo_root().join(TWO_FILAMENTS)).unwrap();
    let input = rewrite_archive(&input, |name, text| {
        if name == MODEL {
            let model = text
                .replace(
                    "transform=\"1 0 0 0 1 0 0 0 1 110 116 5\"",
                    "transform=\"1 0 0 0 1 0 0 0 1 80 30 5\"",
                )
                .replace(
                    "transform=\"1 0 0 0 1 0 0 0 1 110 104 5\"",
                    "transform=\"1 0 0 0 1 0 0 0 1 80 80 5\"",
                );
            assert_ne!(model, text, "fixture build items changed");
            Some(model)
        } else if name == PROJECT {
            let mut value: serde_json::Value = serde_json::from_str(text).unwrap();
            value["printable_area"] = serde_json::json!(["0x0", "120x0", "120x120", "0x120"]);
            value["wipe_tower_x"] = serde_json::json!(["1"]);
            value["wipe_tower_y"] = serde_json::json!(["1"]);
            value["prime_tower_width"] = serde_json::json!("20");
            value["wipe_tower_wall_type"] = serde_json::json!("rectangle");
            value["prime_tower_brim_width"] = serde_json::json!("0");
            value["purge_in_prime_tower"] = serde_json::json!("0");
            value["wipe_tower_no_sparse_layers"] =
                serde_json::json!(if compacted { "1" } else { "0" });
            value["enable_prime_tower"] = serde_json::json!(if tower { "1" } else { "0" });
            Some(value.to_string())
        } else {
            None
        }
    });
    PlaterSession::load(input).unwrap()
}

#[test]
fn plater_fill_bed_keeps_clear_of_normal_and_compacted_prime_tower() {
    let filled = |compacted: bool, tower: bool, copies: bool| {
        let mut session = tower_fill_session(compacted, tower);
        let added = if copies {
            session.fill_bed_with_copies((0, 0), settings()).unwrap()
        } else {
            session.fill_bed_with_instances((0, 0), settings()).unwrap()
        };
        (added, session)
    };
    let (no_tower_instances, _) = filled(false, false, false);
    let (normal_instances, _) = filled(false, true, false);
    let (compacted_instances, _) = filled(true, true, false);
    let (normal_copies, _) = filled(false, true, true);
    let (compacted_copies, _) = filled(true, true, true);
    assert!(normal_instances > 0, "normal tower fill made room");
    assert!(
        normal_instances < no_tower_instances,
        "normal tower is an obstacle"
    );
    assert!(compacted_instances > 0, "compacted tower fill made room");
    assert!(
        compacted_instances < normal_instances,
        "compacted tower keeps a larger clearance: {compacted_instances} vs {normal_instances}"
    );
    assert_eq!(normal_copies, normal_instances);
    assert_eq!(compacted_copies, compacted_instances);
}

/// A two-filament belt project whose object 0 straddles the belt's open edge.
fn belt_flush_session(axis: &str, angle: i32, beyond_open: bool, open_max: bool) -> PlaterSession {
    let input = std::fs::read(repo_root().join(TWO_FILAMENTS)).unwrap();
    let input = rewrite_archive(&input, |name, text| {
        if name == MODEL {
            let edge_axis = if axis == "x" { "y" } else { "x" };
            let center = if beyond_open == open_max { 116 } else { 4 };
            let (x0, y0) = if edge_axis == "y" {
                (50, center)
            } else {
                (center, 50)
            };
            let (x1, y1) = if edge_axis == "y" { (50, 50) } else { (60, 50) };
            let model = text
                .replace(
                    "transform=\"1 0 0 0 1 0 0 0 1 110 116 5\"",
                    &format!("transform=\"1 0 0 0 1 0 0 0 1 {x0} {y0} 5\""),
                )
                .replace(
                    "transform=\"1 0 0 0 1 0 0 0 1 110 104 5\"",
                    &format!("transform=\"1 0 0 0 1 0 0 0 1 {x1} {y1} 5\""),
                );
            assert_ne!(model, text, "fixture build items changed");
            Some(model)
        } else if name == PROJECT {
            let mut value: serde_json::Value = serde_json::from_str(text).unwrap();
            value["printable_area"] = serde_json::json!(["0x0", "120x0", "120x120", "0x120"]);
            value["belt_printer"] = serde_json::json!("1");
            value["belt_printer_infinite_y"] = serde_json::json!("1");
            value["belt_slice_rotation"] = serde_json::json!(axis);
            value["belt_slice_rotation_angle"] = serde_json::json!(angle.to_string());
            value["enable_prime_tower"] = serde_json::json!("0");
            Some(value.to_string())
        } else {
            None
        }
    });
    PlaterSession::load(input).unwrap()
}

#[test]
fn belt_infinite_axis_opens_the_far_or_start_edge_for_plate_membership_and_flush_options() {
    for (axis, angle, open_max) in [
        ("x", 45, true),
        ("x", -45, false),
        ("y", 45, false),
        ("y", -45, true),
    ] {
        let open = belt_flush_session(axis, angle, true, open_max);
        assert!(
            open.shows_flush_options(0).unwrap(),
            "tilt {axis} {angle}: part across the open edge is on the plate"
        );
        let closed = belt_flush_session(axis, angle, false, open_max);
        assert!(
            !closed.shows_flush_options(0).unwrap(),
            "tilt {axis} {angle}: part across the closed opposite edge is outside"
        );
    }
}
