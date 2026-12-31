//! A1/A2: Orca Filament Library candidates and installed-filament visibility
//! of the published material overlay.

use serde_json::json;

use super::published_overlay_support::{
    CREALITY, fixture as real_fixture, material_entry, metadata, neutral_metadata, overlay_case,
    try_published_session,
};

fn installed(fixture: &mut super::published_overlay_fixture::Fixture, names: &[&str]) {
    fixture.installed = names.iter().map(|name| (*name).to_owned()).collect();
}

#[test]
fn published_visibility_a1_library_candidate_included() {
    let Some(mut fixture) = real_fixture(CREALITY, &["Generic PLA @Creality"], vec![]) else {
        return;
    };
    installed(&mut fixture, &["Generic PLA @Creality"]);
    let entry = material_entry!(
        0,
        "PETG-CF",
        "Generic PETG-CF @System",
        "",
        "",
        json!(["filament_retraction_length"]),
        false,
        json!([]),
        true,
        "PETG-CF",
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
fn published_visibility_a2_exact_hidden_name_taken() {
    let Some(mut fixture) = real_fixture(CREALITY, &["Generic PLA @Creality"], vec![]) else {
        return;
    };
    installed(
        &mut fixture,
        &["Generic PLA @Creality", "Generic ABS @Creality"],
    );
    let entry = material_entry!(
        0,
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
fn published_visibility_a2_unknown_name_not_taken() {
    let Some(mut fixture) = real_fixture(CREALITY, &["Generic PLA @Creality"], vec![]) else {
        return;
    };
    installed(
        &mut fixture,
        &["Generic PLA @Creality", "Generic ABS @Creality"],
    );
    let entry = material_entry!(
        0,
        "PETG",
        "Unknown PETG",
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
}

#[test]
fn published_visibility_a2_dealias_repoints_installed_only() {
    let Some(mut fixture) = real_fixture(
        CREALITY,
        &["Generic PLA @Creality", "Generic PLA @Creality"],
        vec![],
    ) else {
        return;
    };
    installed(
        &mut fixture,
        &["Generic PLA @Creality", "Generic ABS @Creality"],
    );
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
            "",
        ),
        material_entry!(
            1,
            "ABS",
            "Unknown ABS",
            "",
            "",
            json!(["filament_retraction_length"]),
            false,
            json!([]),
            true,
            "ABS",
            false,
            "",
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
fn published_visibility_b5_renamed_from_chain_has_no_depth_limit() {
    let mut extras = Vec::new();
    for index in 0..10 {
        let mut record = json!({
            "name": format!("Chain{index}"),
            "filament_id": "",
            "setting_id": "",
            "visible": true,
            "config": {"filament_type": ["PLA"], "filament_vendor": ["Generic"]}
        });
        if index > 0 {
            record["renamed_from"] = json!([format!("Chain{}", index - 1)]);
        }
        extras.push(record);
    }
    let Some(mut fixture) = real_fixture(CREALITY, &["Generic PLA @Creality"], extras) else {
        return;
    };
    installed(&mut fixture, &["Generic PLA @Creality"]);
    let entry = material_entry!(
        0,
        "PLA",
        "Chain0",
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
fn published_visibility_c9_flush_resize_error_propagates() {
    let Some(fixture) = real_fixture(CREALITY, &["Generic PLA @Creality"], vec![]) else {
        return;
    };
    let overrides =
        ares_core::ConfigOverrides::from_json(br#"{"flush_multiplier":["0.3","0.3"]}"#).unwrap();
    assert!(try_published_session(&fixture, &overrides, &neutral_metadata()).is_err());
}

#[test]
fn published_visibility_d13_detached_copy_enters_sorted() {
    let Some(mut fixture) = real_fixture(CREALITY, &["Generic PLA @Creality"], vec![]) else {
        return;
    };
    installed(
        &mut fixture,
        &["Generic PLA @Creality", "Generic PETG @Creality"],
    );
    let entries = json!([
        material_entry!(
            0,
            "PETG",
            "Generic AAA",
            "",
            "",
            json!(["filament_type"]),
            true,
            json!(["filament_type"]),
            false,
            "",
            false,
            "",
        ),
        material_entry!(
            1,
            "PETG",
            "",
            "",
            "",
            json!(["filament_retraction_length"]),
            false,
            json!([]),
            true,
            "PETG",
            false,
            "",
        )
    ]);
    overlay_case(
        &fixture,
        json!({}),
        json!({}),
        metadata(
            json!([]),
            entries,
            "filament_colour = #FF0000\nfilament_type = PETG\nfilament_vendor = Generic\nfilament_retraction_length = 0.9\n",
            None,
        ),
    );
}

#[test]
fn published_visibility_d14_slot_key_grows_vector_with_first_value() {
    let target = json!({
        "name": "VariantTarget",
        "filament_id": "",
        "setting_id": "",
        "visible": true,
        "config": {
            "filament_type": ["PLA"],
            "filament_vendor": ["Generic"],
            "filament_extruder_variant": ["Direct Drive Standard", "Direct Drive High Flow"],
            "filament_retraction_length": ["0.8"]
        }
    });
    let Some(mut fixture) = real_fixture(CREALITY, &["VariantTarget"], vec![target]) else {
        return;
    };
    installed(&mut fixture, &["VariantTarget"]);
    let entry = material_entry!(
        0,
        "PLA",
        "VariantTarget",
        "",
        "",
        json!(["filament_retraction_length#1"]),
        false,
        json!([]),
        false,
        "",
        false,
        "",
    );
    let overrides =
        ares_core::ConfigOverrides::from_json(br#"{"filament_retraction_length":["0.8"]}"#)
            .unwrap();
    let metadata = metadata(
        json!([]),
        json!([entry]),
        "filament_colour = #FF0000\nfilament_retraction_length = 0.9,1.1\nfilament_self_index = 1,1\nfilament_extruder_variant = \"Direct Drive Standard\";\"Direct Drive High Flow\"\n",
        None,
    );
    let session = try_published_session(&fixture, &overrides, &metadata).unwrap();
    let selection = session.project().preset_selection().unwrap();
    let config = serde_json::to_value(&selection.filaments[0].edited.config).unwrap();
    assert_eq!(config["filament_retraction_length"], json!(["0.8", "1.1"]));
    assert!(session.published_open().unwrap().skipped_keys.is_empty());
}

#[test]
fn published_visibility_e1_detached_preset_document_uses_compat_version() {
    let Some(mut fixture) = real_fixture(CREALITY, &["Generic PLA @Creality"], vec![]) else {
        return;
    };
    installed(&mut fixture, &["Generic PLA @Creality"]);
    let entries = json!([material_entry!(
        0,
        "PETG",
        "Generic AAA",
        "",
        "",
        json!(["filament_type"]),
        true,
        json!(["filament_type"]),
        false,
        "",
        false,
        "",
    )]);
    let metadata = metadata(
        json!([]),
        entries,
        "filament_colour = #FF0000\nfilament_type = PETG\nfilament_vendor = Generic\n",
        None,
    );
    let session =
        try_published_session(&fixture, &ares_core::ConfigOverrides::default(), &metadata).unwrap();
    let opened = session.opened_presets().unwrap();
    let value = serde_json::to_value(&opened).unwrap();
    let documents = value
        .get("documents")
        .and_then(serde_json::Value::as_array)
        .expect("opened preset documents");
    let detached = documents
        .iter()
        .find(|doc| doc["origin"] == "project_embedded" && doc["kind"] == "filament")
        .expect("detached preset document");
    let document: serde_json::Value =
        serde_json::from_str(detached["document"].as_str().unwrap()).unwrap();
    assert_eq!(document["version"], "2.5.0.5");
    assert_eq!(document["from"], "project");
    assert_eq!(document["name"], detached["name"]);
    assert!(document.get("instantiation").is_none());
    let parsed = ares_core::parse_preset_bundle(
        detached["document"].as_str().unwrap().as_bytes(),
        "filament.json",
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(&parsed).unwrap()["profiles"][0]["type"],
        "filament"
    );
}
