//! S3b material overlay points 6-10 against real presets.

use serde_json::json;

use super::published_overlay_support::{
    A1, H2D, fixture as real_fixture, material_entry, metadata, overlay_case,
};

#[test]
fn published_materials_06_growth_and_gap_check_use_changed_entries() {
    let Some(fixture) = real_fixture(
        H2D,
        &["Generic PLA @BBL H2D", "Generic PLA High Speed @BBL H2D"],
        vec![],
    ) else {
        return;
    };
    let printer = json!({
        "nozzle_diameter": ["0.4", "0.4"],
        "extruder_type": ["Direct Drive", "Direct Drive"],
        "single_extruder_multi_material": "0"
    });
    let entry = material_entry!(
        4,
        "PLA",
        "",
        "",
        "",
        json!(["filament_is_mixed", "filament_mixed_components"]),
        false,
        json!([]),
        false,
        "",
        true,
        "#123456",
    );
    overlay_case(
        &fixture,
        json!({}),
        printer,
        metadata(
            json!([]),
            json!([entry]),
            "filament_colour = #111111;#222222;#333333;#444444;#123456\nfilament_is_mixed = 0,0,0,0,1\nfilament_mixed_components = ;;;;\"1,2\"\n",
            None,
        ),
    );
}

#[test]
fn published_materials_07_relocation_only_when_slot_changes() {
    let Some(fixture) = real_fixture(
        A1,
        &[
            "Generic PLA @BBL A1",
            "Generic PETG @BBL A1",
            "Generic PLA Silk @BBL A1",
            "Generic PLA-CF @BBL A1",
        ],
        vec![],
    ) else {
        return;
    };
    let entry = material_entry!(
        4,
        "PLA",
        "",
        "",
        "",
        json!(["filament_is_mixed", "filament_mixed_components"]),
        false,
        json!([]),
        false,
        "",
        true,
        "#123456",
    );
    overlay_case(
        &fixture,
        json!({}),
        json!({}),
        metadata(
            json!([]),
            json!([entry]),
            "filament_colour = #111111;#222222;#333333;#444444;#123456\nfilament_is_mixed = 0,0,0,0,1\nfilament_mixed_components = ;;;;\"1,2\"\n",
            None,
        ),
    );
}

#[test]
fn published_materials_08_full_copy_layout_dedup_and_colour() {
    let Some(fixture) = real_fixture(
        A1,
        &[
            "Generic PLA @BBL A1",
            "Generic PETG @BBL A1",
            "Generic PLA Silk @BBL A1",
            "Generic PLA-CF @BBL A1",
        ],
        vec![],
    ) else {
        return;
    };
    let entries = json!([
        material_entry!(
            0,
            "PLA",
            "Generic PLA @BBL X1C",
            "GFSL99_04",
            "",
            json!([]),
            true,
            json!(["filament_retraction_length", "filament_flow_ratio"]),
            false,
            "",
            true,
            "#00FF00"
        ),
        material_entry!(
            1,
            "PLA",
            "Generic PLA @BBL X1C",
            "GFSL99_04",
            "",
            json!([]),
            true,
            json!(["filament_retraction_length", "filament_flow_ratio"]),
            false,
            "",
            true,
            "#112233"
        ),
        material_entry!(
            2,
            "PLA",
            "",
            "",
            "",
            json!([]),
            true,
            json!([]),
            false,
            "",
            true,
            "#222222"
        ),
        material_entry!(
            3,
            "PLA",
            "",
            "",
            "",
            json!([]),
            true,
            json!([]),
            false,
            "",
            true,
            "#333333"
        )
    ]);
    overlay_case(
        &fixture,
        json!({}),
        json!({}),
        metadata(
            json!([]),
            entries,
            "filament_colour = #00FF00\nfilament_self_index = 1,1,2,2\nfilament_extruder_variant = \"Direct Drive Standard\";\"Direct Drive High Flow\";\"Direct Drive Standard\";\"Direct Drive High Flow\"\nfilament_retraction_length = 0.9,1.0,1.1,1.2\nfilament_flow_ratio = 0.9\n",
            None,
        ),
    );
}

#[test]
fn published_materials_09_mixed_validation_only_with_cell_and_stoi() {
    let Some(fixture) = real_fixture(A1, &["Generic PLA @BBL A1"], vec![]) else {
        return;
    };
    let entry = material_entry!(
        0,
        "PLA",
        "",
        "",
        "",
        json!(["filament_is_mixed", "filament_mixed_components"]),
        false,
        json!([]),
        false,
        "",
        false,
        "",
    );
    overlay_case(
        &fixture,
        json!({}),
        json!({}),
        metadata(
            json!([]),
            json!([entry.clone()]),
            "filament_is_mixed = 1\n",
            None,
        ),
    );

    let Some(four) = real_fixture(
        A1,
        &[
            "Generic PLA @BBL A1",
            "Generic PETG @BBL A1",
            "Generic PLA Silk @BBL A1",
            "Generic PLA-CF @BBL A1",
        ],
        vec![],
    ) else {
        return;
    };
    overlay_case(
        &four,
        json!({}),
        json!({}),
        metadata(
            json!([]),
            json!([entry.clone()]),
            "filament_is_mixed = 1,0,0,0\nfilament_mixed_components = \"2,3x\";;;\n",
            None,
        ),
    );
    overlay_case(
        &four,
        json!({}),
        json!({}),
        metadata(
            json!([]),
            json!([entry]),
            "filament_is_mixed = 1,0,0,0\nfilament_mixed_components = \"-1,2\";;;\n",
            None,
        ),
    );
}

#[test]
fn published_materials_10_shared_preset_values_stay_shared() {
    let Some(fixture) = real_fixture(A1, &["Generic PLA @BBL A1", "Generic PLA @BBL A1"], vec![])
    else {
        return;
    };
    let entry = material_entry!(
        1,
        "PLA",
        "",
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
            "filament_retraction_length = 0.9,1.1\n",
            None,
        ),
    );
}
