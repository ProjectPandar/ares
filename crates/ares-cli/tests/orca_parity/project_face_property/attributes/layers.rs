use super::{CONTROL, Cursor, Write, security};

#[test]
fn unknown_root_child_policy_is_retained() {
    rejects("layer-root-child", "<objects><future/></objects>");
}

#[test]
fn unknown_object_child_policy_is_retained() {
    rejects(
        "layer-object-child",
        "<objects><object id=\"1\"><future/></object></objects>",
    );
}

#[test]
fn unknown_range_child_policy_is_retained() {
    rejects(
        "layer-range-child",
        "<objects><object id=\"1\"><range min_z=\"0\" max_z=\"1\"><future/></range></object></objects>",
    );
}

#[test]
fn unknown_option_child_policy_is_retained() {
    rejects(
        "layer-option-child",
        "<objects><object id=\"1\"><range min_z=\"0\" max_z=\"1\"><option opt_key=\"layer_height\">0.2<future/></option></range></object></objects>",
    );
}

fn rejects(label: &str, xml: &str) {
    let mut writer = zip::ZipWriter::new_append(Cursor::new(CONTROL.to_vec())).unwrap();
    writer
        .start_file(
            "Metadata/layer_config_ranges.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
    writer.write_all(xml.as_bytes()).unwrap();
    security::check_rejection(
        label,
        writer.finish().unwrap().into_inner(),
        "invalid project layer configuration ranges XML: unknown field",
    );
}
