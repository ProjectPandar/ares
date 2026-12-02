use super::*;

#[test]
fn detaching_an_unselected_attachment_reuses_the_pristine_export() {
    let dir = fixture();
    let accepted = revision(&guest('A'), &declaration());
    let overrides = json!({});
    let mut session = Session::open(&dir);
    session.slice("unselected.gcode", &overrides, &accepted, "built");
    session.command(json!({"command": "detach"}), "detached", &Value::Null);
    session.slice("detached.gcode", &overrides, &Value::Null, "reused");
    let reference = one_shot(&dir, "reference-unattached.gcode", &overrides, false);
    for output in ["unselected.gcode", "detached.gcode"] {
        assert!(fs::read(dir.join(output)).unwrap() == reference, "{output}");
    }
    session.close();
}
