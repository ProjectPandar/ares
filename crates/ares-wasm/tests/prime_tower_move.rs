//! `clampPrimeTower` and `movePrimeTower` do what the core session does.

use ares_wasm::PlaterSession;

const PROJECT: &[u8] = include_bytes!("../../../tests/parity/validation/print-bed-two-plates.3mf");

#[test]
fn a_dragged_tower_stops_and_is_stored_as_in_the_core() {
    let mut session =
        PlaterSession::new(PROJECT.to_vec(), "print-bed-two-plates.3mf".to_string()).unwrap();
    let mut core = ares_core::PlaterSession::load(PROJECT.to_vec()).unwrap();
    let tower = core.prime_tower_previews().unwrap().remove(0);
    let wanted = [tower.position[0] + 1000.0, tower.position[1]];
    let bounds = tower.bounds.concat();
    let stop = core.clamp_prime_tower(tower.plate, tower.bounds, wanted);
    assert!(stop[0] < wanted[0]);
    assert_eq!(
        session
            .clamp_prime_tower(tower.plate, &bounds, &wanted)
            .unwrap(),
        stop
    );

    session
        .move_prime_tower(tower.plate, &bounds, &wanted)
        .unwrap();
    core.move_prime_tower(tower.plate, tower.bounds, wanted);
    let moved = core.prime_tower_previews().unwrap().remove(0);
    assert!((moved.position[0] - stop[0]).abs() < 1e-3);
    let json: serde_json::Value =
        serde_json::from_str(&session.prime_tower_previews().unwrap()).unwrap();
    assert_eq!(json[0], serde_json::to_value(&moved).unwrap());
}
