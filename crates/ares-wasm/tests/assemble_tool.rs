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
