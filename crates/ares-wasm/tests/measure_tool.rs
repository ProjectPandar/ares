use ares_core::PlaterSession;
use ares_core::measure::Vec3;
use ares_core::plater::SelectionFrame;
use ares_core::plater::SelectionMode;
use serde_json::Value;

const CUBES: &[u8] = include_bytes!("../../../tests/parity/bbl-type1-tower/whole-cubes-off.3mf");

fn world_normal(session: &PlaterSession, face: usize) -> [f64; 3] {
    let object = &session.project().objects()[0];
    let volume = &object.volumes()[0];
    let world = object.instances()[0].transform().then(volume.transform());
    let tri = volume.mesh().triangles()[face];
    let point = |index: u32| {
        let p = volume.mesh().vertices()[index as usize];
        let q = world.transform_point(p);
        [q.x, q.y, q.z]
    };
    let [a, b, c] = [point(tri[0]), point(tri[1]), point(tri[2])];
    let n = [
        (b[1] - a[1]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[1] - a[1]),
        (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]),
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]),
    ];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    [n[0] / length, n[1] / length, n[2] / length]
}

fn centroid(session: &PlaterSession, face: usize) -> Vec3 {
    let object = &session.project().objects()[0];
    let volume = &object.volumes()[0];
    let world = object.instances()[0].transform().then(volume.transform());
    let tri = volume.mesh().triangles()[face];
    let mut sum = [0.0; 3];
    for &index in &tri {
        let q = world.transform_point(volume.mesh().vertices()[index as usize]);
        sum[0] += q.x;
        sum[1] += q.y;
        sum[2] += q.z;
    }
    Vec3::new(sum[0] / 3.0, sum[1] / 3.0, sum[2] / 3.0)
}

#[test]
fn measure_session_selects_measures_units_resets_and_releases() {
    let mut session = PlaterSession::load(CUBES.to_vec()).unwrap();
    let open: Value = serde_json::from_str(
        &session
            .measure_open(
                &[0, 0, 0],
                false,
                SelectionMode::Instance,
                SelectionFrame::Prepare,
            )
            .unwrap(),
    )
    .unwrap();
    assert_eq!(open["selection"], serde_json::json!([null, null]));
    let first = centroid(&session, 0);
    let picked: Value =
        serde_json::from_str(&session.measure_pick((0, 0, 0), 0, first, false).unwrap()).unwrap();
    assert!(picked["selection"][0].is_object());
    let n0 = world_normal(&session, 0);
    let other = (1..session.project().objects()[0].volumes()[0]
        .mesh()
        .triangles()
        .len())
        .find(|&face| {
            let n = world_normal(&session, face);
            n[0] * n0[0] + n[1] * n0[1] + n[2] * n0[2] < 0.5
        })
        .unwrap();
    let second: Value = serde_json::from_str(
        &session
            .measure_pick((0, 0, 0), other, centroid(&session, other), false)
            .unwrap(),
    )
    .unwrap();
    assert!(second["selection"][1].is_object());
    assert!(!second["rows"].as_array().unwrap().is_empty());
    let inches: Value = serde_json::from_str(&session.measure_set_inches(true)).unwrap();
    assert_eq!(inches["units"], " in");
    assert!(inches["useInches"].as_bool().unwrap());
    let reset: Value = serde_json::from_str(&session.measure_reset(2)).unwrap();
    assert_eq!(reset["selection"][1], Value::Null);
    let escape: Value = serde_json::from_str(&session.measure_escape()).unwrap();
    assert!(escape["handled"].as_bool().unwrap());
    assert_eq!(escape["state"]["selection"][0], Value::Null);
    let escape: Value = serde_json::from_str(&session.measure_escape()).unwrap();
    assert!(!escape["handled"].as_bool().unwrap());
    session.measure_close();
    let closed: Value = serde_json::from_str(&session.measure_state()).unwrap();
    assert_eq!(closed["selection"], serde_json::json!([null, null]));
}

#[test]
fn measure_model_change_and_selection_gate() {
    let mut session = PlaterSession::load(CUBES.to_vec()).unwrap();
    let empty: Value = serde_json::from_str(
        &session
            .measure_open(&[], false, SelectionMode::Instance, SelectionFrame::Prepare)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(empty["selection"], serde_json::json!([null, null]));
    let first = centroid(&session, 0);
    let blocked: Value =
        serde_json::from_str(&session.measure_pick((0, 0, 0), 0, first, false).unwrap()).unwrap();
    assert_eq!(blocked["selection"], serde_json::json!([null, null]));
    session.measure_close();
    let _: Value = serde_json::from_str(
        &session
            .measure_open(
                &[0, 0, 0],
                false,
                SelectionMode::Instance,
                SelectionFrame::Prepare,
            )
            .unwrap(),
    )
    .unwrap();
    let _: Value =
        serde_json::from_str(&session.measure_pick((0, 0, 0), 0, first, false).unwrap()).unwrap();
    let n0 = world_normal(&session, 0);
    let other = (1..session.project().objects()[0].volumes()[0]
        .mesh()
        .triangles()
        .len())
        .find(|&face| {
            let n = world_normal(&session, face);
            n[0] * n0[0] + n[1] * n0[1] + n[2] * n0[2] < 0.5
        })
        .unwrap();
    let picked: Value = serde_json::from_str(
        &session
            .measure_pick((0, 0, 0), other, centroid(&session, other), false)
            .unwrap(),
    )
    .unwrap();
    assert!(picked["selection"][1].is_object());
    session.translate_instance(0, 0, [25.0, 0.0, 0.0]).unwrap();
    let cleared: Value = serde_json::from_str(&session.measure_state()).unwrap();
    assert_eq!(cleared["selection"], serde_json::json!([null, null]));
    let moved = centroid(&session, 0);
    let next: Value =
        serde_json::from_str(&session.measure_pick((0, 0, 0), 0, moved, false).unwrap()).unwrap();
    assert!(next["selection"][0].is_object());
}

const MULTIPART: &[u8] =
    include_bytes!("../../../tests/parity/belt-placement/ir3-v2-multipart-two-slots.3mf");

#[test]
fn measure_scale_instance_and_volume_modes() {
    let mut whole = PlaterSession::load(MULTIPART.to_vec()).unwrap();
    assert_eq!(whole.project().objects()[0].volumes().len(), 2);
    let instance_before = whole.project().objects()[0].instances()[0].transform();
    let volumes_before: Vec<_> = whole.project().objects()[0]
        .volumes()
        .iter()
        .map(|v| v.transform())
        .collect();
    let _ = whole
        .measure_open(
            &[0, 0, 0, 0, 0, 1],
            false,
            SelectionMode::Instance,
            SelectionFrame::Prepare,
        )
        .unwrap();
    let _ = whole.measure_scale(2.0).unwrap();
    assert_ne!(
        whole.project().objects()[0].instances()[0].transform(),
        instance_before
    );
    for (volume, before) in whole.project().objects()[0]
        .volumes()
        .iter()
        .zip(&volumes_before)
    {
        assert_eq!(volume.transform(), *before);
    }
    whole.measure_close();

    let mut part = PlaterSession::load(MULTIPART.to_vec()).unwrap();
    let instance_before = part.project().objects()[0].instances()[0].transform();
    let selected_before = part.project().objects()[0].volumes()[1].transform();
    let other_before = part.project().objects()[0].volumes()[0].transform();
    let _ = part
        .measure_open(
            &[0, 0, 1],
            false,
            SelectionMode::Volume,
            SelectionFrame::Prepare,
        )
        .unwrap();
    let _ = part.measure_scale(2.0).unwrap();
    let part_instance = part.project().objects()[0].instances()[0].transform();
    assert_eq!(
        part_instance.to_column_major()[12],
        instance_before.to_column_major()[12]
    );
    assert_eq!(
        part_instance.to_column_major()[13],
        instance_before.to_column_major()[13]
    );
    assert_ne!(
        part.project().objects()[0].volumes()[1].transform(),
        selected_before
    );
    assert_eq!(
        part.project().objects()[0].volumes()[0].transform(),
        other_before
    );
}

fn object_min_z(session: &PlaterSession, object: usize) -> f64 {
    let object = &session.project().objects()[object];
    let mut min_z = f64::MAX;
    for instance in object.instances() {
        for volume in object.volumes() {
            let world = instance.transform().then(volume.transform());
            for vertex in volume.mesh().vertices() {
                min_z = min_z.min(world.transform_point(*vertex).z);
            }
        }
    }
    min_z
}

#[test]
fn measure_scale_drops_all_sunk_instances_like_empty_snapshot_do_scale() {
    let mut session = PlaterSession::load(CUBES.to_vec()).unwrap();
    session.set_auto_drop(&[0, 1], false).unwrap();
    session.translate_instance(0, 0, [0.0, 0.0, -10.0]).unwrap();
    session.translate_instance(1, 0, [0.0, 0.0, -10.0]).unwrap();
    session.set_auto_drop(&[0, 1], true).unwrap();
    assert!(object_min_z(&session, 0) < -1.0);
    assert!(object_min_z(&session, 1) < -1.0);
    let _: Value = serde_json::from_str(
        &session
            .measure_open(
                &[0, 0, 0],
                false,
                SelectionMode::Instance,
                SelectionFrame::Prepare,
            )
            .unwrap(),
    )
    .unwrap();
    let _ = session.measure_scale(2.0).unwrap();
    assert!((object_min_z(&session, 0)).abs() < 1e-4);
    assert!((object_min_z(&session, 1)).abs() < 1e-4);
    session.measure_close();

    let mut manual = PlaterSession::load(CUBES.to_vec()).unwrap();
    manual.set_auto_drop(&[0, 1], false).unwrap();
    manual.translate_instance(0, 0, [0.0, 0.0, -10.0]).unwrap();
    manual.translate_instance(1, 0, [0.0, 0.0, -10.0]).unwrap();
    manual.set_auto_drop(&[0], true).unwrap();
    manual.set_auto_drop(&[1], false).unwrap();
    let _: Value = serde_json::from_str(
        &manual
            .measure_open(
                &[0, 0, 0],
                false,
                SelectionMode::Instance,
                SelectionFrame::Prepare,
            )
            .unwrap(),
    )
    .unwrap();
    let _ = manual.measure_scale(2.0).unwrap();
    assert!((object_min_z(&manual, 0)).abs() < 1e-4);
    assert!(object_min_z(&manual, 1) < -1.0);
}
