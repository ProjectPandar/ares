use serde_json::Value;

// Saved one-slot prism with a weak blocker on the right wall and no seam paint.
const PRISM: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/precise-blocked-one-slot.3mf");

#[test]
fn aligned_seam_stops_before_the_blocked_arc() {
    super::compare_project("belt-blocked-aligned", PRISM.to_vec());
}

#[test]
fn rear_seam_stops_at_the_opposite_end_of_the_blocked_arc() {
    super::compare_project("belt-blocked-rear", project("back", true));
}

#[test]
fn aligned_seam_without_the_blocked_tag() {
    super::compare_project("belt-ordinary-aligned", project("aligned", false));
}

#[test]
fn nearest_seam_with_the_blocked_tag() {
    super::compare_project("belt-blocked-nearest", project("nearest", true));
}

#[test]
fn nearest_seam_without_the_blocked_tag() {
    super::compare_project("belt-ordinary-nearest", project("nearest", false));
}

fn project(position: &str, blocked: bool) -> Vec<u8> {
    super::rewrite_project(PRISM, |name, bytes| match name {
        "Metadata/project_settings.config" if position != "aligned" => {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(settings["seam_position"], "aligned");
            settings["seam_position"] = position.into();
            serde_json::to_vec(&settings).unwrap()
        }
        "Metadata/model_settings.config" if !blocked => {
            let config = String::from_utf8(bytes).unwrap();
            let tag = r#"<metadata key="precise_seam_type" value="precise_seam_blocked"/>"#;
            assert_eq!(config.matches(tag).count(), 1);
            config.replace(tag, "").into_bytes()
        }
        _ => bytes,
    })
}
