use ares_core::PlaterSession;
use ares_core::plater::SelectionFrame;
use ares_core::plater::SelectionMode;
use serde_json::Value;

const CUBES: &[u8] = include_bytes!("../../../tests/parity/bbl-type1-tower/whole-cubes-off.3mf");

fn centroid(session: &PlaterSession, object: usize, face: usize) -> ares_core::measure::Vec3 {
    let object = &session.project().objects()[object];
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
    ares_core::measure::Vec3::new(sum[0] / 3.0, sum[1] / 3.0, sum[2] / 3.0)
}

#[test]
fn assemble_activation_mode_warning_and_actions() {
    let mut session = PlaterSession::load(CUBES.to_vec()).unwrap();
    let state: Value = serde_json::from_str(
        &session
            .assemble_open(
                &[0, 0, 0, 1, 0, 0],
                false,
                SelectionMode::Instance,
                SelectionFrame::Prepare,
            )
            .unwrap(),
    )
    .unwrap();
    assert_eq!(state["tool"], "assemble");
    assert_eq!(state["assemblyMode"], "face");
    assert_eq!(state["selection"], serde_json::json!([null, null]));
    // Wrong feature in FACE_FACE: click a cube vertex -> warning, no pick.
    let corner = {
        let object = &session.project().objects()[0];
        let volume = &object.volumes()[0];
        let world = object.instances()[0].transform().then(volume.transform());
        let q = world.transform_point(volume.mesh().vertices()[0]);
        ares_core::measure::Vec3::new(q.x, q.y, q.z)
    };
    let wrong: Value =
        serde_json::from_str(&session.measure_pick((0, 0, 0), 0, corner, true).unwrap()).unwrap();
    assert!(
        wrong["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w.as_str().unwrap().contains("Plane's feature"))
    );
    // Face 1 on object 0, face 2 on object 1 (planes); action state updates.
    let p0 = centroid(&session, 0, 0);
    let _: Value =
        serde_json::from_str(&session.measure_pick((0, 0, 0), 0, p0, false).unwrap()).unwrap();
    let p1 = centroid(&session, 1, 0);
    let picked: Value =
        serde_json::from_str(&session.measure_pick((1, 0, 0), 0, p1, false).unwrap()).unwrap();
    assert!(picked["selection"][1].is_object());
    assert!(
        picked["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w.as_str().unwrap().contains("assemble objects first"))
    );
    // Switch mode clears both picks.
    let switched: Value = serde_json::from_str(
        &session.assemble_set_mode(ares_core::plater::AssemblyMode::PointPoint),
    )
    .unwrap();
    assert_eq!(switched["assemblyMode"], "point");
    assert_eq!(switched["selection"], serde_json::json!([null, null]));
    session.measure_close();
}

const MULTI: &[u8] =
    include_bytes!("../../../tests/parity/mixed-filament-runtime/multi-gap-control.3mf");

fn frame_matrix(
    session: &PlaterSession,
    object: usize,
    instance: usize,
    frame: SelectionFrame,
) -> [f64; 16] {
    let inst = &session.project().objects()[object].instances()[instance];
    match frame {
        SelectionFrame::Prepare => inst.transform().to_column_major(),
        SelectionFrame::Assemble => inst.assemble().unwrap().0.to_column_major(),
    }
}

fn face_point(
    session: &PlaterSession,
    (object, instance, volume): (usize, usize, usize),
    face: usize,
    frame: SelectionFrame,
) -> ares_core::measure::Vec3 {
    let object = &session.project().objects()[object];
    let vol = &object.volumes()[volume];
    let inst = match frame {
        SelectionFrame::Prepare => object.instances()[instance].transform(),
        SelectionFrame::Assemble => object.instances()[instance].assemble().unwrap().0,
    };
    let world = inst.then(vol.transform());
    let tri = vol.mesh().triangles()[face];
    let mut sum = [0.0; 3];
    for &index in &tri {
        let q = world.transform_point(vol.mesh().vertices()[index as usize]);
        sum[0] += q.x;
        sum[1] += q.y;
        sum[2] += q.z;
    }
    ares_core::measure::Vec3::new(sum[0] / 3.0, sum[1] / 3.0, sum[2] / 3.0)
}

fn pick_two(
    session: &mut PlaterSession,
    a: (usize, usize, usize),
    b: (usize, usize, usize),
    frame: SelectionFrame,
) {
    let p0 = face_point(session, a, 0, frame);
    let _: Value = serde_json::from_str(&session.measure_pick(a, 0, p0, false).unwrap()).unwrap();
    let p1 = face_point(session, b, 0, frame);
    let _: Value = serde_json::from_str(&session.measure_pick(b, 0, p1, false).unwrap()).unwrap();
}

#[test]
fn assembly_parallel_distance_writes_only_the_assembly_matrix() {
    let mut session = PlaterSession::load(MULTI.to_vec()).unwrap();
    let key = ares_core::plater::SelectionKey {
        object: 0,
        volume: 0,
        instance: 0,
    };
    session
        .transform_selection(
            SelectionMode::Instance,
            &[key],
            ares_core::plater::SelectionOperation::Translate {
                displacement: [10.0, 0.0, 0.0],
                coordinates: ares_core::plater::CoordinateType::World,
            },
            SelectionFrame::Assemble,
        )
        .unwrap();
    let _: Value = serde_json::from_str(
        &session
            .assemble_open(
                &[0, 0, 0, 1, 0, 0],
                false,
                SelectionMode::Instance,
                SelectionFrame::Assemble,
            )
            .unwrap(),
    )
    .unwrap();
    pick_two(&mut session, (0, 0, 0), (1, 0, 0), SelectionFrame::Assemble);
    let before_a = frame_matrix(&session, 1, 0, SelectionFrame::Assemble);
    let before_p = frame_matrix(&session, 1, 0, SelectionFrame::Prepare);
    let before_first = frame_matrix(&session, 0, 0, SelectionFrame::Assemble);
    let plates = format!("{:?}", session.project().plates());
    let _: Value =
        serde_json::from_str(&session.assemble_action("parallel_distance", 5.0).unwrap()).unwrap();
    let after_a = frame_matrix(&session, 1, 0, SelectionFrame::Assemble);
    assert_eq!(
        frame_matrix(&session, 1, 0, SelectionFrame::Prepare),
        before_p
    );
    assert_eq!(
        frame_matrix(&session, 0, 0, SelectionFrame::Assemble),
        before_first
    );
    assert_ne!(after_a, before_a);
    assert_eq!(format!("{:?}", session.project().plates()), plates);
    let moved = ((after_a[12] - before_a[12]).powi(2)
        + (after_a[13] - before_a[13]).powi(2)
        + (after_a[14] - before_a[14]).powi(2))
    .sqrt();
    assert!((moved - 5.0).abs() < 1e-4, "{moved}");
}

#[test]
fn assembly_part_move_uses_the_rotated_object_axis() {
    let mut session = PlaterSession::load(MULTI.to_vec()).unwrap();
    let key = ares_core::plater::SelectionKey {
        object: 0,
        volume: 0,
        instance: 0,
    };
    session
        .transform_selection(
            SelectionMode::Instance,
            &[key],
            ares_core::plater::SelectionOperation::Rotate {
                radians: [0.0, 0.0, std::f64::consts::FRAC_PI_2],
            },
            SelectionFrame::Assemble,
        )
        .unwrap();
    let _: Value = serde_json::from_str(
        &session
            .assemble_open(
                &[0, 0, 0, 0, 0, 1],
                false,
                SelectionMode::Volume,
                SelectionFrame::Assemble,
            )
            .unwrap(),
    )
    .unwrap();
    pick_two(&mut session, (0, 0, 0), (0, 0, 1), SelectionFrame::Assemble);
    let before = session.project().objects()[0].volumes()[1]
        .transform()
        .to_column_major();
    let _: Value =
        serde_json::from_str(&session.assemble_action("parallel_distance", 5.0).unwrap()).unwrap();
    let after = session.project().objects()[0].volumes()[1]
        .transform()
        .to_column_major();
    let d = [
        after[12] - before[12],
        after[13] - before[13],
        after[14] - before[14],
    ];
    assert!(d[0].abs() < 1e-3 && d[1].abs() < 1e-3, "{d:?}");
    assert!((d[2].abs() - 7.0).abs() < 1e-3, "{d:?}");
}
