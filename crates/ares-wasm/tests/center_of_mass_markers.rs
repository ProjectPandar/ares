//! Center-of-mass Prepare markers through the wasm plater session:
//! per-plate density edits and the client-side instance delta.

use ares_wasm::PlaterSession;

const MIXED: &[u8] = include_bytes!(
    "../../../tests/parity/by-object-filament-header/mixed-parts-by-object-tower.3mf"
);

const HEADER_STRIDE: usize = 5;
const SUM_STRIDE: usize = 11;

fn sum_at(sums: &[f64], index: usize) -> &[f64] {
    &sums[index * SUM_STRIDE..(index + 1) * SUM_STRIDE]
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() <= 1e-9 * expected.abs().max(1.0)
}

#[test]
fn markers_edit_one_filament_density_per_plate() {
    let mut session = PlaterSession::new(
        MIXED.to_vec(),
        "mixed-parts-by-object-tower.3mf".to_string(),
    )
    .unwrap();
    session.duplicate_plate().unwrap();
    let scene: serde_json::Value =
        serde_json::from_str(&session.scene().unwrap().metadata()).unwrap();
    let copied = scene["objects"].as_array().unwrap()[1]["id"]
        .as_u64()
        .unwrap() as u32;
    // The fixture's parts use filament 3; the copied plate's parts switch to filament 2.
    session.remap_filaments(copied, vec![1, 2, 2]).unwrap();
    let mut handle = session.center_of_mass_markers(vec![1.0, 2.0, 1.0]).unwrap();
    let headers = handle.take_headers();
    assert_eq!(headers.len() % HEADER_STRIDE, 0);
    let count = headers.len() / HEADER_STRIDE;
    assert_eq!(handle.count(), count);
    let sums = handle.take_sums();
    assert_eq!(sums.len(), count * SUM_STRIDE);
    let plates: Vec<usize> = (0..count)
        .filter(|&i| headers[i * HEADER_STRIDE] == 0)
        .collect();
    assert_eq!(plates.len(), 2, "headers: {headers:?}");
    let objects: Vec<usize> = (0..count)
        .filter(|&i| headers[i * HEADER_STRIDE] == 1)
        .collect();
    assert_eq!(objects.len(), 2, "headers: {headers:?}");
    let bodies: Vec<usize> = (0..count)
        .filter(|&i| headers[i * HEADER_STRIDE] == 3)
        .collect();
    assert_eq!(bodies.len(), 4, "headers: {headers:?}");
    let plate0 = sum_at(&sums, plates[0])[0];
    let plate1 = sum_at(&sums, plates[1])[0];
    assert!(plate0 > 0.0 && plate1 > 0.0);
    assert!(close(plate1, plate0 * 2.0), "{plate0} {plate1}");
    // Editing filament 3 changes only plate 0; plate 1 keeps filament 2's mass.
    let mut edited = session.center_of_mass_markers(vec![1.0, 2.0, 3.0]).unwrap();
    let edited_sums = edited.take_sums();
    let edited_headers = edited.take_headers();
    let edited_plates: Vec<usize> = (0..edited_headers.len() / HEADER_STRIDE)
        .filter(|&i| edited_headers[i * HEADER_STRIDE] == 0)
        .collect();
    assert_eq!(edited_plates.len(), 2);
    assert!(close(
        sum_at(&edited_sums, edited_plates[0])[0],
        plate0 * 3.0
    ));
    assert!(close(sum_at(&edited_sums, edited_plates[1])[0], plate1));
}

#[test]
fn instance_delta_matches_moving_the_instance_and_asking_again() {
    let mut session = PlaterSession::new(
        MIXED.to_vec(),
        "mixed-parts-by-object-tower.3mf".to_string(),
    )
    .unwrap();
    let densities = vec![1.24, 1.24, 1.24];
    let mut handle = session.center_of_mass_markers(densities.clone()).unwrap();
    let headers = handle.take_headers();
    let boxes = handle.take_boxes();
    let count = headers.len() / HEADER_STRIDE;
    let object = (0..count)
        .find(|&i| headers[i * HEADER_STRIDE] == 1)
        .unwrap();
    let body = (0..count)
        .find(|&i| headers[i * HEADER_STRIDE] == 3)
        .unwrap();
    let plate = (0..count)
        .find(|&i| headers[i * HEADER_STRIDE] == 0)
        .unwrap();
    let shift = [11.0, -5.0, 0.0];
    let delta = [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, shift[0], shift[1], shift[2],
        1.0,
    ];
    let mut moved = handle.transformed_instance(0, 0, delta.to_vec()).unwrap();
    let moved_headers = moved.take_headers();
    let moved_sums = moved.take_sums();
    let moved_boxes = moved.take_boxes();
    session.translate(0, 0, shift.to_vec(), "world").unwrap();
    let mut asked = session.center_of_mass_markers(densities).unwrap();
    let asked_sums = asked.take_sums();
    let asked_boxes = asked.take_boxes();
    for (index, expected) in [(object, object), (body, body), (plate, plate)] {
        assert_eq!(
            moved_headers[index * HEADER_STRIDE],
            headers[index * HEADER_STRIDE]
        );
        let got = sum_at(&moved_sums, index);
        let want = sum_at(&asked_sums, expected);
        for (a, b) in got.iter().zip(want) {
            assert!(close(*a, *b), "sum index {index}: {a} vs {b}");
        }
        let got_box = &moved_boxes[index * 6..index * 6 + 6];
        let want_box = &asked_boxes[expected * 6..expected * 6 + 6];
        for (a, b) in got_box.iter().zip(want_box) {
            assert!((a - b).abs() <= 1e-9, "box index {index}: {a} vs {b}");
        }
    }
    let original_box = &boxes[object * 6..object * 6 + 6];
    let moved_box = &moved_boxes[object * 6..object * 6 + 6];
    assert_eq!(moved_box[0], original_box[0] + shift[0]);
    assert_eq!(moved_box[1], original_box[1] + shift[1]);
    assert_eq!(moved_box[2], original_box[2] + shift[2]);
}
