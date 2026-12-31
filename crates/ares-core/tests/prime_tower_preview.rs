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
