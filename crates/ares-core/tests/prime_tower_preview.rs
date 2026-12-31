//! Prime tower previews follow the edited scene, not the opened file.

use ares_core::{ConfigOverrides, PlaterSession};

const PROJECT: &[u8] =
    include_bytes!("../../../tests/parity/by-object-filament-header/ordinary-by-layer-tower.3mf");

#[test]
fn previews_with_empty_overrides_follow_the_edited_scene() {
    let mut session = PlaterSession::load(PROJECT.to_vec()).unwrap();
    session.duplicate_plate().unwrap();
    let plain = session.prime_tower_previews().unwrap();
    let composed = session
        .prime_tower_previews_with_overrides(&ConfigOverrides::default())
        .unwrap();
    assert_eq!(composed, plain);
}

#[test]
fn another_filament_prime_volume_changes_the_tower_size() {
    const BRIM_OFF: &[u8] =
        include_bytes!("../../../tests/parity/type1-generated-footprint/brim-off.3mf");
    let session = PlaterSession::load(BRIM_OFF.to_vec()).unwrap();
    let original = session
        .prime_tower_previews_with_overrides(&ConfigOverrides::default())
        .unwrap();
    let overrides = ConfigOverrides::from_json(br#"{"filament_prime_volume":["30"]}"#).unwrap();
    let changed = session
        .prime_tower_previews_with_overrides(&overrides)
        .unwrap();
    assert_eq!(original.len(), 1);
    assert_eq!(changed.len(), 1);
    assert_ne!(changed[0].size, original[0].size);
    let expected = 31.656855_f32 as f64;
    assert!(
        (changed[0].size[0] - expected).abs() < 1e-4,
        "size {:?}",
        changed[0].size
    );
}
