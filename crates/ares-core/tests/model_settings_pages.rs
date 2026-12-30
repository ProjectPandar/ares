//! Object, part and height range settings pages (`TabPrintModel::on_value_change`,
//! Tab.cpp:3927-4066): values are stored unchanged, including equal inherited values and
//! nullable vector slots (`nil`).

use std::io::Read;

use ares_core::{ConfigOverrides, PlaterSession};

const H2D: &[u8] =
    include_bytes!("../../../tests/parity/nozzle-id-diameters/h2d-canonical-startup.3mf");
const RANGE: &[u8] = include_bytes!("../../../tests/parity/object-layer-ranges/modifier-range.3mf");

fn entry(bytes: &[u8], name: &str) -> String {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut file = archive.by_name(name).unwrap();
    let mut text = String::new();
    file.read_to_string(&mut text).unwrap();
    text
}

#[test]
fn object_part_and_range_setters_keep_partial_nil_vectors_and_equal_values() {
    let mut session = PlaterSession::load(H2D.to_vec()).unwrap();
    session
        .set_object_option(0, "outer_wall_speed", Some("nil,nil,nil,50,nil,nil,nil"))
        .unwrap();
    session
        .set_object_option(0, "wall_loops", Some("2"))
        .unwrap();
    let object = session.project().object_options(0);
    assert_eq!(
        object.get("outer_wall_speed").map(String::as_str),
        Some("nil,nil,nil,50,nil,nil,nil")
    );
    assert_eq!(object.get("wall_loops").map(String::as_str), Some("2"));

    session
        .set_volume_option(0, 0, "outer_wall_speed", Some("nil,50"))
        .unwrap();
    assert_eq!(
        session
            .project()
            .volume_options(0, 0)
            .get("outer_wall_speed")
            .map(String::as_str),
        Some("nil,50")
    );
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let xml = entry(&saved, "Metadata/model_settings.config");
    assert!(
        xml.contains(r#"<metadata key="outer_wall_speed" value="nil,nil,nil,50,nil,nil,nil"/>"#)
    );
    assert!(xml.contains(r#"<metadata key="outer_wall_speed" value="nil,50"/>"#));
    assert!(xml.contains(r#"<metadata key="wall_loops" value="2"/>"#));

    let mut range = PlaterSession::load(RANGE.to_vec()).unwrap();
    range
        .set_layer_range_option(0, (0.3, 0.6), "outer_wall_speed", Some("nil,50"))
        .unwrap();
    let saved = range.save_project(&ConfigOverrides::default()).unwrap();
    let xml = entry(&saved, "Metadata/layer_config_ranges.xml");
    assert!(xml.contains(r#"<option opt_key="outer_wall_speed">nil,50</option>"#));
}

const SINGLE: &[u8] = include_bytes!("../../../tests/parity/planar-cut/clone-single.3mf");

#[test]
fn current_plate_rule_values_include_the_plate_keys() {
    let mut session = PlaterSession::load(SINGLE.to_vec()).unwrap();
    session.set_plate_spiral_mode(0, Some(true)).unwrap();
    let values = session.plate_rule_values().unwrap();
    let keys: Vec<&str> = values.keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        vec![
            "curr_bed_type",
            "first_layer_print_sequence",
            "first_layer_sequence_choice",
            "other_layers_print_sequence",
            "other_layers_sequence_choice",
            "print_sequence",
            "skirt_start_angle",
            "spiral_mode"
        ]
    );
    let spiral =
        ares_core::decode_config_value_by_key("spiral_mode", &values["spiral_mode"]).unwrap();
    assert_eq!(spiral, "true");
}
