use super::{Volume, with_volumes};
use crate::object_emission_cases::belt_print;

const IR3: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/ir3-v2-single-part.3mf");
const TWO_PARTS: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-placement/ir3-v2-two-slots-separate-parts.3mf"
);
const BLOCKER: Volume = Volume {
    subtype: "support_blocker",
    scale: [0.7, 2.4, 9.0],
    offset: [-1.0, -14.0, -1.0],
    options: &[],
};

#[test]
fn single_placement_enforcer_matches_native() {
    let enforcer = Volume {
        subtype: "support_enforcer",
        ..BLOCKER
    };
    let input = super::super::rewrite_project(&with_volumes(IR3, &[enforcer]), |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        config["enable_support"] = serde_json::json!("1");
        serde_json::to_vec(&config).unwrap()
    });
    belt_print::compare_project_with_native("belt-single-enforcer", input, |_| {});
}

#[test]
fn blocker_and_modifier_matches_native() {
    let modifier = Volume {
        subtype: "modifier_part",
        options: &[("wall_loops", "3")],
        ..BLOCKER
    };
    belt_print::compare_project_with_native(
        "belt-blocker-modifier",
        with_volumes(IR3, &[BLOCKER, modifier]),
        |_| {},
    );
}

#[test]
fn negative_and_blocker_matches_native() {
    let cutter = Volume {
        subtype: "negative_part",
        ..BLOCKER
    };
    belt_print::compare_project_with_native(
        "belt-negative-blocker",
        with_volumes(IR3, &[cutter, BLOCKER]),
        |_| {},
    );
}

#[test]
fn multi_slot_part_override_matches_native() {
    let input = super::super::rewrite_project(TWO_PARTS, |name, bytes| {
        if name != "Metadata/model_settings.config" {
            return bytes;
        }
        let xml = String::from_utf8(bytes).unwrap();
        xml.replacen(
            "</part>",
            "<metadata key=\"wall_loops\" value=\"3\"/></part>",
            1,
        )
        .into_bytes()
    });
    belt_print::compare_project_with_native("belt-multislot-override", input, |_| {});
}
