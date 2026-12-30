use serde_json::{Value, json};

fn create(points: Value, texture: &str, model: &str) -> Value {
    serde_json::from_str(
        &ares_wasm::bed_shape_create_json(&points.to_string(), texture, model).unwrap(),
    )
    .unwrap()
}

fn request(state: &Value, operation: Value) -> Value {
    let response =
        ares_wasm::bed_shape_request_json(&state.to_string(), &operation.to_string()).unwrap();
    serde_json::from_str(&response).unwrap()
}

#[test]
fn wasm_bed_shape_binding_exposes_state_operations_and_errors() {
    let state = create(
        json!([[0.0, 0.0], [200.0, 0.0], [200.0, 200.0], [0.0, 200.0]]),
        "old/logo.png",
        "old/bed.stl",
    );
    assert_eq!(state["page"], "rectangle");
    assert_eq!(state["pageName"], "Rectangular");
    assert_eq!(state["rectSizeText"], json!(["200", "200"]));
    assert_eq!(state["shape"].as_array().unwrap().len(), 4);

    let response = request(
        &state,
        json!({"op": "setRectSize", "x": "300000", "y": "150"}),
    );
    assert_eq!(response["message"], "Value is out of range.");
    assert_eq!(response["state"]["rectSizeText"], json!(["214700", "150"]));
    let state = response["state"].clone();

    let response = request(
        &state,
        json!({"op": "loadTexture", "value": "bad/logo.jpg"}),
    );
    assert_eq!(response["message"], "Invalid file format.");
    assert_eq!(response["state"]["texture"], "");

    let response = request(
        &state,
        json!({"op": "loadTexture", "value": "0123456789abcdef/logo.png"}),
    );
    assert_eq!(response["message"], Value::Null);
    assert_eq!(response["state"]["texture"], "0123456789abcdef/logo.png");

    let response = request(&response["state"], json!({"op": "accept"}));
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
    let response = request(&empty, json!({"op": "accept"}));
    assert_eq!(response["accept"], Value::Null);

    let response = serde_json::from_str::<Value>(
        &ares_wasm::bed_shape_load_stl_json(&state.to_string(), "bad.obj", b"bytes").unwrap(),
    )
    .unwrap();
    assert_eq!(response["message"], "Invalid file format.");
}
