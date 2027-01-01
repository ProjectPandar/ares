use ares_core::plater::CoordinateType;
use ares_core::plater::{
    PlaterSession, SelectionFrame, SelectionKey, SelectionMode, SelectionOperation,
};

const CUBE: &[u8] = include_bytes!("../../../tests/parity/orca_cli_ender3.3mf");
const BELOW: &[u8] = include_bytes!("../../../tests/parity/sinking-contour/below-bed.3mf");

#[test]
fn sinking_contour_returns_the_eight_band_triangles_and_empty_on_the_bed() {
    let mut session = PlaterSession::load(CUBE.to_vec()).unwrap();
    assert!(session.sinking_contours().unwrap().is_empty());
    let key = SelectionKey {
        object: 0,
        volume: 0,
        instance: 0,
    };
    session
        .transform_selection(
            SelectionMode::Instance,
            &[key],
            SelectionOperation::Translate {
                displacement: [0.0, 0.0, -3.0],
                coordinates: CoordinateType::World,
            },
            SelectionFrame::Prepare,
        )
        .unwrap();
    let contours = session.sinking_contours().unwrap();
    assert_eq!(contours.len(), 1);
    assert_eq!(
        (contours[0].object, contours[0].volume, contours[0].instance),
        (0, 0, 0)
    );
    assert_eq!(contours[0].vertices.len(), 8 * 9);
    assert!(
        contours[0]
            .vertices
            .as_chunks::<3>()
            .0
            .iter()
            .all(|p| (p[2] - 0.015).abs() < 1e-5)
    );
}

#[test]
fn sinking_contour_is_empty_when_the_part_is_completely_below_the_bed() {
    let session = PlaterSession::load(BELOW.to_vec()).unwrap();
    assert!(session.sinking_contours().unwrap().is_empty());
}
