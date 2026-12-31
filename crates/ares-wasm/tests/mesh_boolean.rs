//! WASM-side Mesh Boolean binding: tagged outcome JSON plus the layout answer.

use ares_wasm::PlaterSession;

const PAINTED: &[u8] =
    include_bytes!("../../../tests/parity/painted-beam/painted-split-beam-on.3mf");
const OPEN: &[u8] = include_bytes!("../../../tests/parity/mesh-boolean/open.3mf");

fn edit(operation: &str) -> String {
    serde_json::json!({
        "object": 0,
        "source": 0,
        "tool": 1,
        "operation": operation,
        "deleteInput": true,
        "keepPainting": false,
    })
    .to_string()
}

#[test]
fn mesh_boolean_returns_tagged_outcome_and_layout() {
    let mut session =
        PlaterSession::from_bytes(PAINTED.to_vec(), "painted.3mf".to_owned()).unwrap();
    let outcome: serde_json::Value =
        serde_json::from_str(&session.mesh_boolean(&edit("union")).unwrap()).unwrap();
    assert_eq!(outcome["status"], "applied");
    assert_eq!(outcome["newVolume"].as_u64().unwrap(), 0);
    assert_eq!(outcome["toolDeletion"], "deleted");
    let new_volume_id = outcome["newVolumeId"].as_u64().unwrap();
    let layout: serde_json::Value = serde_json::from_str(&session.layout().unwrap()).unwrap();
    assert_eq!(layout["objects"][0]["volumes"].as_array().unwrap().len(), 1);
    assert_eq!(
        layout["objects"][0]["volumes"][0]["id"].as_u64().unwrap(),
        new_volume_id
    );

    let mut session = PlaterSession::from_bytes(OPEN.to_vec(), "open.3mf".to_owned()).unwrap();
    let outcome: serde_json::Value =
        serde_json::from_str(&session.mesh_boolean(&edit("union")).unwrap()).unwrap();
    assert_eq!(outcome["status"], "failed");
    assert_eq!(
        outcome["warning"],
        "Unable to perform boolean operation on selected parts"
    );
    let layout: serde_json::Value = serde_json::from_str(&session.layout().unwrap()).unwrap();
    assert_eq!(layout["objects"][0]["volumes"].as_array().unwrap().len(), 2);
}
