use ares_core::plater::{PlaterSession, SelectionKey};

const CUBE: &[u8] = include_bytes!("../../../tests/parity/orca_cli_ender3.3mf");

#[test]
fn sinking_contour_returns_the_eight_band_triangles_and_empty_on_the_bed() {
    let mut session = PlaterSession::from_bytes(CUBE.to_vec(), "cube10.3mf".to_owned()).unwrap();
    let key = SelectionKey {
        object: 0,
        volume: 0,
        instance: 0,
    };
    assert!(session.sinking_contour(&[key]).unwrap().is_empty());
    session
        .transform_selection(
            ares_core::plater::SelectionMode::Instance,
            &[key],
            ares_core::plater::SelectionOperation::Translate {
                displacement: [0.0, 0.0, -3.0],
                coordinates: ares_core::plater::CoordinateType::World,
            },
        )
        .unwrap();
    let contour = session.sinking_contour(&[key]).unwrap();
    assert_eq!(contour.len(), 8 * 9);
    assert!(
        contour
            .as_chunks::<3>()
            .0
            .iter()
            .all(|p| (p[2] - 0.015).abs() < 1e-5)
    );
}
