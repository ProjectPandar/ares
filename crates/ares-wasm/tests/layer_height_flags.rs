//! The scene and layout answers carry the per-object variable-layer and layer-height-allowed
//! flags (`Plater::layers_height_allowed`, `Plater.cpp:15189-15200`).

use ares_wasm::PlaterSession;
use serde_json::Value;

const DOME: &[u8] = include_bytes!("../../../tests/parity/object-layer-profiles/dome.3mf");

#[test]
fn scene_and_layout_carry_the_layer_height_flags() {
    let mut session = PlaterSession::from_bytes(DOME.to_vec(), "dome.3mf".to_owned()).unwrap();
    let scene = session.scene().unwrap();
    let metadata: Value = serde_json::from_str(&scene.metadata()).unwrap();
    assert_eq!(metadata["objects"][0]["hasVariableLayer"], false);
    assert_eq!(metadata["objects"][0]["layerHeightAllowed"], true);

    let layout: Value = serde_json::from_str(&session.layout().unwrap()).unwrap();
    assert_eq!(layout["objects"][0]["hasVariableLayer"], false);
    assert_eq!(layout["objects"][0]["layerHeightAllowed"], true);
}
