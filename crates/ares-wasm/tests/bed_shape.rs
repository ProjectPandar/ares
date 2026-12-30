use serde_json::{Value, json};

fn create(points: Value, texture: &str, model: &str) -> Value {
    let session = ares_wasm::BedShapeSession::new(&points.to_string(), texture, model)
        .ok()
        .unwrap();
    serde_json::from_str(&session.state().unwrap()).unwrap()
}

fn request(session: &mut ares_wasm::BedShapeSession, operation: (&str, &str, &str)) -> Value {
    let response = session
        .request(operation.0, operation.1, operation.2)
        .ok()
        .unwrap();
    serde_json::from_str(&response).unwrap()
}

#[test]
fn wasm_bed_shape_binding_exposes_state_operations_and_errors() {
    let points = json!([[0.0, 0.0], [200.0, 0.0], [200.0, 200.0], [0.0, 200.0]]);
    let state = create(points.clone(), "old/logo.png", "old/bed.stl");
    assert_eq!(state["page"], "rectangle");
    assert_eq!(state["rectSizeText"], json!(["200", "200"]));
    assert_eq!(state["shape"].as_array().unwrap().len(), 4);

    let mut session =
        ares_wasm::BedShapeSession::new(&points.to_string(), "old/logo.png", "old/bed.stl")
            .ok()
            .unwrap();

    let response = request(&mut session, ("setRectSize", "300000", "150"));
    assert_eq!(response["message"], "Value is out of range.");
    assert_eq!(response["state"]["rectSizeText"], json!(["214700", "150"]));

    let response = request(&mut session, ("loadTexture", "bad/logo.jpg", ""));
    assert_eq!(response["message"], "Invalid file format.");
    assert_eq!(response["state"]["texture"], "");

    let response = request(
        &mut session,
        ("loadTexture", "0123456789abcdef/logo.png", ""),
    );
    assert_eq!(response["message"], Value::Null);
    assert_eq!(response["state"]["texture"], "0123456789abcdef/logo.png");

    let response = request(&mut session, ("accept", "", ""));
    assert_eq!(
        response["accept"]["bedCustomTexture"],
        "0123456789abcdef/logo.png"
    );
    assert_eq!(
        response["accept"]["printableArea"]
            .as_array()
            .unwrap()
            .len(),
        4
    );

    let empty = create(json!([]), "", "");
    assert_eq!(empty["shape"], json!([]));
    let mut empty = ares_wasm::BedShapeSession::new("[]", "", "").ok().unwrap();
    let response = request(&mut empty, ("accept", "", ""));
    assert_eq!(response["accept"], Value::Null);

    let response = session.load_stl("bad.obj", b"bytes".to_vec()).ok().unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&response).unwrap()["message"],
        "Invalid file format."
    );
}
