use super::{Tools::Only, compare, rewrite_project};
use regex::Regex;

const CENTER: &[u8] =
    include_bytes!("../../../../../../../tests/parity/belt-placement/two-part-precise-center.3mf");
const BLOCKED: &[u8] =
    include_bytes!("../../../../../../../tests/parity/belt-placement/two-part-precise-blocked.3mf");

#[tokio::test]
async fn centers_the_seam_with_all_features_on_the_second_slot() {
    compare("original-center", CENTER.to_vec(), Only(1)).await;
}

#[tokio::test]
async fn avoids_the_blocked_seam_with_all_features_on_the_second_slot() {
    compare("original-blocked", BLOCKED.to_vec(), Only(1)).await;
}

#[tokio::test]
async fn keeps_the_second_slot_after_removing_the_center_helper() {
    compare("center-no-helper", without_helper(CENTER), Only(1)).await;
}

#[tokio::test]
async fn keeps_the_second_slot_after_removing_the_blocked_helper() {
    compare("blocked-no-helper", without_helper(BLOCKED), Only(1)).await;
}

fn without_helper(project: &[u8]) -> Vec<u8> {
    rewrite_project(project, |name, bytes| {
        let pattern = match name {
            "3D/3dmodel.model" => r#"    <component [^>]*objectid="3"[^>]*/>\n"#,
            "3D/Objects/two-region-prism_1.model" => r#"(?s)  <object id="3".*?</object>\n"#,
            "Metadata/model_settings.config" => r#"(?s)    <part id="3".*?</part>\n"#,
            _ => return bytes,
        };
        let mut xml = String::from_utf8(bytes).unwrap();
        let record = Regex::new(pattern).unwrap().find(&xml).unwrap().range();
        xml.replace_range(record, "");
        xml.into_bytes()
    })
}
