//! Field precedence and renamed_from resolution cases for published materials.

use serde_json::json;

use super::published_overlay_support::{
    CREALITY, fixture as real_fixture, material_entry, metadata, overlay_case,
};

fn installed(fixture: &mut super::published_overlay_fixture::Fixture, names: &[&str]) {
    fixture.installed = names.iter().map(|name| (*name).to_owned()).collect();
}

#[test]
fn published_visibility_b2_empty_field_wins_over_default() {
    let empty = json!({
        "name": "EmptyType",
        "filament_id": "",
        "setting_id": "",
        "visible": true,
        "config": {"filament_type": [""], "filament_vendor": ["Generic"]}
    });
    let Some(mut fixture) = real_fixture(CREALITY, &["Generic ABS @Creality"], vec![empty]) else {
        return;
    };
    installed(&mut fixture, &["Generic ABS @Creality"]);
    let entry = material_entry!(
        0,
        "PLA",
        "Unknown PLA",
        "",
        "",
        json!(["filament_retraction_length"]),
        false,
        json!([]),
        true,
        "PLA",
        false,
        "",
    );
    overlay_case(
        &fixture,
        json!({}),
        json!({}),
        metadata(
            json!([]),
            json!([entry]),
            "filament_colour = #FF0000\nfilament_retraction_length = 0.9\n",
            None,
        ),
    );
}

#[test]
fn published_visibility_b5_renamed_name_only_and_altered_through_renamed_from() {
    let Some(mut fixture) = real_fixture(CREALITY, &["Generic PLA @Creality"], vec![]) else {
        return;
    };
    installed(&mut fixture, &["Generic PLA @Creality"]);
    let entry = material_entry!(
        0,
        "PETG",
        "Creality Generic PETG",
        "",
        "",
        json!(["filament_retraction_length"]),
        false,
        json!([]),
        true,
        "PETG",
        false,
        "",
    );
    overlay_case(
        &fixture,
        json!({}),
        json!({}),
        metadata(
            json!([]),
            json!([entry]),
            "filament_colour = #FF0000\nfilament_retraction_length = 0.9\n",
            None,
        ),
    );

    let Some(mut fixture) = real_fixture(CREALITY, &["Generic ABS @Creality"], vec![]) else {
        return;
    };
    installed(&mut fixture, &["Generic ABS @Creality"]);
    let entry = material_entry!(
        0,
        "PLA",
        "Old Generic Silk PLA @Creality",
        "",
        "",
        json!(["filament_retraction_length"]),
        false,
        json!([]),
        true,
        "PLA",
        false,
        "",
    );
    overlay_case(
        &fixture,
        json!({}),
        json!({}),
        metadata(
            json!([]),
            json!([entry]),
            "filament_colour = #FF0000\nfilament_retraction_length = 0.9\n",
            None,
        ),
    );
}
