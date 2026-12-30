use serde_json::{Value, json};

fn create(points: Value, texture: &str, model: &str) -> Value {
    serde_json::from_str(
        &ares_wasm::bed_shape_create_json(&points.to_string(), texture, model).unwrap(),
    )
    .unwrap()
}

fn request(points: Value, texture: &str, model: &str, request: (&str, &str, &str)) -> Value {
    let response =
        ares_wasm::bed_shape_request_json(&points.to_string(), texture, model, request).unwrap();
    serde_json::from_str(&response).unwrap()
}

#[test]
fn wasm_bed_shape_binding_exposes_state_operations_and_errors() {
    let points = json!([[0.0, 0.0], [200.0, 0.0], [200.0, 200.0], [0.0, 200.0]]);
    let state = create(points.clone(), "old/logo.png", "old/bed.stl");
    assert_eq!(state["page"], "rectangle");
    assert_eq!(state["pageName"], "Rectangular");
    assert_eq!(state["rectSizeText"], json!(["200", "200"]));
    assert_eq!(state["shape"].as_array().unwrap().len(), 4);

    let response = request(
        points.clone(),
        "old/logo.png",
        "old/bed.stl",
        ("setRectSize", "300000", "150"),
    );
    assert_eq!(response["message"], "Value is out of range.");
    assert_eq!(response["state"]["rectSizeText"], json!(["214700", "150"]));

    let response = request(
        points.clone(),
        "old/logo.png",
        "old/bed.stl",
        ("loadTexture", "bad/logo.jpg", ""),
    );
    assert_eq!(response["message"], "Invalid file format.");
    assert_eq!(response["state"]["texture"], "");

    let response = request(
        points.clone(),
        "old/logo.png",
        "old/bed.stl",
        ("loadTexture", "0123456789abcdef/logo.png", ""),
    );
    assert_eq!(response["message"], Value::Null);
    assert_eq!(response["state"]["texture"], "0123456789abcdef/logo.png");

    let response = request(
        points.clone(),
        "old/logo.png",
        "old/bed.stl",
        ("accept", "", ""),
    );
    assert_eq!(response["accept"]["bedCustomTexture"], "old/logo.png");
    assert_eq!(
        response["accept"]["printableArea"]
            .as_array()
            .unwrap()
            .len(),
        4
    );

    let empty = create(json!([]), "", "");
    let response = request(json!([]), "", "", ("accept", "", ""));
    assert_eq!(response["accept"], Value::Null);
    assert_eq!(empty["shape"], json!([]));

    let response = serde_json::from_str::<Value>(
        &ares_wasm::bed_shape_load_stl_json(&points.to_string(), "", "", "bad.obj", b"bytes")
            .unwrap(),
    )
    .unwrap();
    assert_eq!(response["message"], "Invalid file format.");
}
