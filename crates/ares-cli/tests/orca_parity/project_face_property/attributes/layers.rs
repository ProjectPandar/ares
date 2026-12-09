use super::{CONTROL, Cursor, Write, check};

#[test]
fn unknown_root_child_matches_native_whole_output() {
    accepts("layer-root-child", "<objects><future/></objects>");
}

#[test]
fn invalid_root_id_does_not_read_range_payload() {
    accepts(
        "layer-invalid-root-skips-payload",
        "<objects><future><range><option/></range></future></objects>",
    );
}

#[test]
fn unknown_object_child_matches_native_whole_output() {
    accepts(
        "layer-object-child",
        "<objects><object id=\"1\"><future/></object></objects>",
    );
}

#[test]
fn unknown_range_child_matches_native_whole_output() {
    accepts(
        "layer-range-child-valid-context",
        "<objects><object id=\"1\"><range min_z=\"0\" max_z=\"1\"><future/><option opt_key=\"layer_height\">0.2</option></range></object></objects>",
    );
}

#[test]
fn unknown_option_child_matches_native_whole_output() {
    accepts(
        "layer-option-child",
        "<objects><object id=\"1\"><range min_z=\"0\" max_z=\"1\"><option opt_key=\"layer_height\">0.2<future/></option></range></object></objects>",
    );
}

#[test]
fn root_child_name_does_not_override_its_literal_id() {
    accepts(
        "layer-root-alias-valid-id",
        "<objects><future id=\"1\"><range min_z=\"0\" max_z=\"1\"><option opt_key=\"layer_height\">0.2</option></range></future></objects>",
    );
}

#[test]
fn option_direct_text_ignores_child_text() {
    accepts(
        "layer-option-split-text",
        "<objects><object id=\"1\"><range min_z=\"0\" max_z=\"1\"><option opt_key=\"layer_height\">0.<future>ignored</future>2</option></range></object></objects>",
    );
}

fn accepts(label: &str, xml: &str) {
    let mut writer = zip::ZipWriter::new_append(Cursor::new(CONTROL.to_vec())).unwrap();
    writer
        .start_file(
            "Metadata/layer_config_ranges.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
    writer.write_all(xml.as_bytes()).unwrap();
    check(label, &writer.finish().unwrap().into_inner());
}
