use ares_core::{ArrangeScope, ArrangeSettings, PlaterSession};
use serde_json::json;

const OBJECT_METADATA: &str =
    "<object id=\"2\">\n    <metadata key=\"name\" value=\"cube10.stl\"/>";

fn settings() -> ArrangeSettings {
    ArrangeSettings {
        distance: 0.0,
        enable_rotation: false,
        allow_multi_materials_on_same_plate: true,
        avoid_extrusion_cali_region: false,
        align_to_y_axis: false,
    }
}

#[test]
fn projects_bed_material_keepout_on_a_tilted_belt_like_native() {
    let input = super::project_with(
        true,
        false,
        &[
            ("belt_slice_rotation_angle", json!("60")),
            (
                "bed_exclude_area",
                json!(["0x80", "220x80", "220x120", "0x120"]),
            ),
        ],
        false,
        |_, bytes| bytes,
    );
    super::compare_project_with_native("keepout-projection", input, |native| {
        assert!(native.contains(";TYPE:Outer wall"));
    });
}

#[test]
fn reserves_belt_brim_strips_in_arrange() {
    let items = |brim: &str| {
        super::project_with(
            true,
            false,
            &[
                ("belt_slice_rotation_angle", json!("0")),
                ("brim_type", json!(brim)),
                ("brim_width", json!("10")),
            ],
            false,
            |member, bytes| match member {
                "3D/3dmodel.model" => {
                    let model = String::from_utf8(bytes).unwrap();
                    let from = "  <item objectid=\"2\" p:UUID=\"00000002-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 110 110 0\" printable=\"1\" auto_drop=\"1\"/>\n";
                    assert_eq!(model.matches(from).count(), 1);
                    model
                        .replace(
                            from,
                            "  <item objectid=\"2\" transform=\"10.5 0 0 0 19.5 0 0 0 1 0 0 0\" printable=\"1\" auto_drop=\"1\"/>\n  <item objectid=\"2\" transform=\"10.5 0 0 0 19.5 0 0 0 1 0 0 0\" printable=\"1\" auto_drop=\"1\"/>\n",
                        )
                        .into_bytes()
                }
                _ => bytes,
            },
        )
    };
    let plates = |input| {
        let mut session = PlaterSession::load(input).unwrap();
        session.arrange(ArrangeScope::All, settings()).unwrap();
        session.plates().len()
    };
    assert_eq!(
        plates(items("no_brim")),
        1,
        "the two parts fit one bare bed"
    );
    assert_eq!(
        plates(items("outer_only")),
        2,
        "two 105 mm parts cannot share the 200 mm interior between the 10 mm brim strips"
    );
}

#[test]
fn skips_the_belt_purge_prism_when_arranging() {
    let input = super::project_with(
        true,
        false,
        &[("belt_slice_rotation_angle", json!("0"))],
        false,
        |member, bytes| match member {
            "Metadata/model_settings.config" => {
                let config = String::from_utf8(bytes).unwrap();
                assert_eq!(config.matches(OBJECT_METADATA).count(), 1);
                config
                    .replace(
                        OBJECT_METADATA,
                        "<object id=\"2\">\n    <metadata key=\"name\" value=\"cube10.stl\"/>\n    <metadata key=\"belt_purge_tower_object\" value=\"1\"/>",
                    )
                    .into_bytes()
            }
            _ => bytes,
        },
    );
    let mut session = PlaterSession::load(input).unwrap();
    let before = session.instance_transform(0, 0).unwrap().to_column_major();
    session.arrange(ArrangeScope::All, settings()).unwrap();
    let after = session.instance_transform(0, 0).unwrap().to_column_major();
    assert_eq!(after, before, "the marked belt purge prism was arranged");
}
