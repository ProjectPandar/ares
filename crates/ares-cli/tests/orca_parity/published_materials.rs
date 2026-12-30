//! S3b material overlay points 1-5 against real presets.

use serde_json::{Value, json};

use super::published_overlay_support::{
    A1, CREALITY, fixture as real_fixture, material_entry, metadata, overlay_case,
    overlay_case_with_project,
};

#[test]
fn published_materials_01_dealias_shared_grown_slot() {
    let Some(fixture) = real_fixture(CREALITY, &["Generic PLA @Creality"], vec![]) else {
        return;
    };
    let entries = json!([
        material_entry!(
            0,
            "PLA",
            "Generic PLA @Creality",
            "",
            "",
            json!(["filament_retraction_length"]),
            false,
            json!([]),
            true,
            "PLA",
            false,
            ""
        ),
        material_entry!(
            1,
            "PETG",
            "Generic PETG @Creality",
            "",
            "",
            json!(["filament_retraction_length"]),
            false,
            json!([]),
            true,
            "PETG",
            false,
            ""
        )
    ]);
    overlay_case(
        &fixture,
        json!({}),
        json!({}),
        metadata(
            json!([]),
            entries,
            "filament_colour = #FF0000;#00FF00\nfilament_retraction_length = 0.9,1.1\n",
            None,
        ),
    );
}

#[test]
fn published_materials_02_candidate_choice_alias_compatible_hidden_referenced() {
    let Some(alias) = real_fixture(A1, &["Generic ABS @BBL A1"], vec![]) else {
        return;
    };
    let entry = material_entry!(
        0,
        "PLA",
        "Generic PLA @BBL X1C",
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
        &alias,
        json!({}),
        json!({}),
        metadata(
            json!([]),
            json!([entry]),
            "filament_retraction_length = 0.9\n",
            None,
        ),
    );

    let hidden = json!({
        "name": "Hidden PETG",
        "filament_id": "HID",
        "setting_id": "HIDDEN_ID",
        "visible": false,
        "config": {"filament_type": ["PETG"], "filament_vendor": ["Generic"], "filament_colour": ["#FFFFFF"]}
    });
    let Some(hidden_fixture) = real_fixture(A1, &["Generic ABS @BBL A1"], vec![hidden]) else {
        return;
    };
    let entry = material_entry!(
        0,
        "PETG",
        "",
        "HIDDEN_ID",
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
        &hidden_fixture,
        json!({}),
        json!({}),
        metadata(
            json!([]),
            json!([entry]),
            "filament_retraction_length = 0.9\n",
            None,
        ),
    );

    let Some(referenced) =
        real_fixture(A1, &["Generic PLA @BBL A1", "Generic ABS @BBL A1"], vec![])
    else {
        return;
    };
    let entry = material_entry!(
        0,
        "ABS",
        "Generic ABS @BBL A1",
        "",
        "",
        json!(["filament_retraction_length"]),
        false,
        json!([]),
        true,
        "ABS",
        false,
        "",
    );
    overlay_case(
        &referenced,
        json!({}),
        json!({}),
        metadata(
            json!([]),
            json!([entry]),
            "filament_retraction_length = 0.9,1.0\n",
            None,
        ),
    );

    let incompatible = json!({
        "name": "Only Incompatible",
        "filament_id": "INC",
        "setting_id": "",
        "visible": true,
        "config": {
            "filament_type": ["ZZZ"], "filament_vendor": ["Generic"], "filament_colour": ["#ABCDEF"],
            "compatible_printers": ["Nonexistent Printer"]
        }
    });
    let Some(incompatible_fixture) =
        real_fixture(CREALITY, &["Generic PLA @Creality"], vec![incompatible])
    else {
        return;
    };
    let entry = material_entry!(
        0,
        "ZZZ",
        "Only Incompatible",
        "",
        "",
        json!(["filament_retraction_length"]),
        false,
        json!([]),
        true,
        "ZZZ",
        false,
        "",
    );
    overlay_case(
        &incompatible_fixture,
        json!({}),
        json!({}),
        metadata(
            json!([]),
            json!([entry]),
            "filament_retraction_length = 0.9\n",
            None,
        ),
    );
}

#[test]
fn published_materials_03_colour_survives_type_gate_refusal() {
    let Some(fixture) = real_fixture(A1, &["Generic PLA @BBL A1"], vec![]) else {
        return;
    };
    let entry = material_entry!(
        0,
        "NOPE",
        "NoSuch",
        "",
        "",
        json!(["filament_retraction_length"]),
        false,
        json!([]),
        true,
        "NOPE",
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
            "filament_retraction_length = 0.9\n",
            None,
        ),
    );
}

#[test]
fn published_materials_04_mixed_moves_snapshot_and_placeholders() {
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
            2,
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
            "#111111"
        ),
        material_entry!(
            3,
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
            "#222222"
        )
    ]);
    overlay_case(
        &fixture,
        json!({}),
        json!({}),
        metadata(
            json!([]),
            entries,
            "filament_colour = #FF0000;#00FF00;#0000FF;#FFFF00;#FF00FF;#00FFFF\nfilament_is_mixed = 0,0,1,1,0,0\nfilament_mixed_components = ;;\"1,2\";\"1,2\";;\n",
            None,
        ),
    );

    let Some(placeholder) = real_fixture(
        super::published_overlay_support::H2D,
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
    let entries = json!([
        material_entry!(
            3,
            "PLA",
            "",
            "",
            "",
            json!([]),
            false,
            json!([]),
            false,
            "",
            true,
            "#333333"
        ),
        material_entry!(
            4,
            "PLA",
            "",
            "",
            "",
            json!([]),
            false,
            json!([]),
            false,
            "",
            true,
            "#444444"
        )
    ]);
    overlay_case(
        &placeholder,
        json!({}),
        printer,
        metadata(
            json!([]),
            entries,
            "filament_colour = #111111;#222222;#555555;#666666;#777777\nfilament_mixed_components = ;;;\"1,2\";\"1,2\";\n",
            None,
        ),
    );
}

#[test]
fn published_materials_05_receiver_mix_relocation_after_growth() {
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
    let mut project: Value = fixture.project.clone();
    project["filament_is_mixed"] = json!(["0", "1", "0", "1"]);
    project["filament_mixed_components"] = json!(["", "1,2", "", "1,3"]);
    project["filament_mixed_sublayer_ratios"] = json!(["", "0.5", "", "0.5"]);
    project["filament_colour"] = json!(["#111111", "#222222", "#333333", "#444444"]);
    project["filament_multi_colour"] = json!(["#111111", "#222222", "#333333", "#444444"]);
    project["filament_map"] = json!(["1", "1", "1", "1"]);
    project["filament_volume_map"] = json!(["0", "0", "0", "0"]);
    let entry = material_entry!(
        0,
        "PLA",
        "",
        "",
        "",
        json!([]),
        false,
        json!([]),
        false,
        "",
        true,
        "#AAAAAA",
    );
    overlay_case_with_project(
        &fixture,
        json!({}),
        json!({}),
        metadata(
            json!([]),
            json!([entry]),
            "filament_colour = #AAAAAA;#BBBBBB;#CCCCCC;#DDDDDD\n",
            None,
        ),
        project,
    );
}
