//! `primeTowerPreviews()` JSON matches the core previews of the same project.

use ares_wasm::PlaterSession;

const PROJECT: &[u8] = include_bytes!("../../../tests/parity/validation/print-bed-two-plates.3mf");

#[test]
fn prime_tower_previews_json_matches_core() {
    let session =
        PlaterSession::new(PROJECT.to_vec(), "print-bed-two-plates.3mf".to_string()).unwrap();
    let json: serde_json::Value =
        serde_json::from_str(&session.prime_tower_previews().unwrap()).unwrap();
    let core = ares_core::PlaterSession::load(PROJECT.to_vec()).unwrap();
    let expected = serde_json::to_value(core.prime_tower_previews().unwrap()).unwrap();
    let list = json.as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["position"].as_array().unwrap().len(), 2);
    assert!(
        list.iter()
            .any(|item| item["position"][0].as_f64().unwrap() > 0.0)
    );
    assert_eq!(json, expected);
}
