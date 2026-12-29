use ares_core::{CurrentPrinter, PresetCatalogHandle, printer_preset_variant_value};
use serde_json::{Value, json};
fn printer_preset_doc(
    name: &str,
    model: &str,
    variant: &str,
    nozzle: &[&str],
    inherits: Option<&str>,
) -> Value {
    let mut document = json!({
        "type": "machine",
        "name": name,
        "from": "User",
        "version": "2.5.5.0",
        "instantiation": "true",
        "printer_model": model,
        "printer_variant": variant,
        "nozzle_diameter": nozzle
    });
    if let Some(inherits) = inherits {
        document["inherits"] = json!(inherits);
    }
    document
}

#[test]
fn nozzle_variant_pick_matches_v2_5_5_preset_rules() {
    let mut profiles = Vec::new();
    let mut add =
        |name: &str, model: &str, variant: &str, inherits: Option<&str>, nozzle: &[&str]| {
            profiles.push(printer_preset_doc(name, model, variant, nozzle, inherits));
        };
    for variant in ["0.4", "0.6", "0.8", "1.0"] {
        add(
            &format!("Test Printer {variant} nozzle"),
            "Test Printer",
            variant,
            None,
            &[variant],
        );
    }
    add(
        "Alt Printer 0.6 nozzle",
        "Test Printer",
        "0.6",
        None,
        &["0.6"],
    );
    add(
        "Alt Printer 1.0 nozzle",
        "Test Printer",
        "1.0",
        None,
        &["1.0"],
    );
    add(
        "Alt Draft",
        "Test Printer",
        "0.6",
        Some("Alt Printer 0.6 nozzle"),
        &["0.6"],
    );
    add(
        "Alt Wide",
        "Test Printer",
        "1.0",
        Some("Alt Printer 1.0 nozzle"),
        &["1.0"],
    );
    add(
        "Changed Variant",
        "Test Printer",
        "0.5",
        Some("Test Printer 0.6 nozzle"),
        &["0.5"],
    );
    add(
        "Custom",
        "Test Printer",
        "0.4",
        Some("Test Printer 0.4 nozzle"),
        &["0.4"],
    );
    add(
        "Draft 0.4",
        "Test Printer",
        "0.4",
        Some("Test Printer 0.4 nozzle"),
        &["0.4"],
    );
    add(
        "Draft 0.6",
        "Test Printer",
        "0.6",
        Some("Test Printer 0.6 nozzle"),
        &["0.6"],
    );
    add(
        "Big Nozzle",
        "Test Printer",
        "0.4",
        Some("Test Printer 0.4 nozzle"),
        &["1.2"],
    );
    add(
        "No Variant",
        "Test Printer",
        "",
        Some("Test Printer 0.4 nozzle"),
        &["0.4"],
    );
    add(
        "Mixed",
        "Test Printer",
        "0.4",
        Some("Test Printer 0.4 nozzle"),
        &["0.6", "0.4"],
    );
    add(
        "Chain Printer 0.4 nozzle",
        "Chain Printer",
        "0.4",
        None,
        &["0.4"],
    );
    add(
        "Chain Printer 0.6 nozzle",
        "Chain Printer",
        "0.6",
        None,
        &["0.6"],
    );
    add(
        "Mine",
        "Chain Printer",
        "0.4",
        Some("Chain Printer 0.4 nozzle"),
        &["0.4"],
    );
    add(
        "Tuned",
        "Chain Printer",
        "0.6",
        Some("Chain Printer 0.6 nozzle"),
        &["0.6"],
    );
    add("Second", "Chain Printer", "0.6", Some("Tuned"), &["0.6"]);
    for variant in ["0.4", "0.6", "0.8"] {
        add(
            &format!("My Printer {variant} nozzle"),
            "My Printer",
            variant,
            None,
            &[variant],
        );
    }
    add(
        "Tweak",
        "My Printer",
        "0.4",
        Some("My Printer 0.4 nozzle"),
        &["0.4"],
    );
    add(
        "Wide",
        "My Printer",
        "0.6",
        Some("My Printer 0.6 nozzle"),
        &["0.6"],
    );
    add("HF Printer 0.4 nozzle", "HF Printer", "0.4", None, &["0.4"]);
    add(
        "HF Printer 0.8 HF nozzle",
        "HF Printer",
        "0.8HF",
        None,
        &["0.8"],
    );
    add(
        "AA User",
        "HF Printer",
        "0.4",
        Some("HF Printer 0.4 nozzle"),
        &["0.4"],
    );
    add(
        "ZZ User",
        "HF Printer",
        "0.8HF",
        Some("HF Printer 0.8 HF nozzle"),
        &["0.8"],
    );
    let catalog_json = json!({
        "vendors": [],
        "imports": [{ "profiles": profiles }]
    })
    .to_string();
    let catalog = PresetCatalogHandle::from_json(&catalog_json).unwrap();
    let variant = |name: &str| catalog.printer_preset_variant(name).unwrap();
    assert_eq!(variant("Big Nozzle"), "1.2");
    assert_eq!(variant("Custom"), "0.4");
    assert_eq!(variant("Mixed"), "0.4");
    assert_eq!(variant("No Variant"), "");
    assert_eq!(variant("ZZ User"), "0.8HF");
    assert_eq!(printer_preset_variant_value(true, "0.4", &[1.2]), "0.4");
    assert_eq!(printer_preset_variant_value(false, "0.4", &[0.8]), "0.8");
    assert_eq!(
        catalog.printer_preset_variant_with_nozzle_diameter("Custom", &[0.8]),
        Some("0.8".to_owned())
    );
    assert_eq!(
        catalog.printer_preset_variant_with_nozzle_diameter("Big Nozzle", &[0.8]),
        Some("0.8".to_owned())
    );
    let pick = |selected: &str, selected_variant: &str, variant: &str| {
        catalog
            .printer_preset_of_variant(
                variant,
                CurrentPrinter {
                    name: selected,
                    printer_variant: selected_variant,
                },
            )
            .unwrap()
    };
    assert_eq!(pick("Draft 0.4", "0.4", "0.6"), "Draft 0.6");
    assert_eq!(pick("Custom", "0.4", "0.6"), "Draft 0.6");
    assert_eq!(pick("Mine", "0.4", "0.6"), "Second");
    assert_eq!(pick("Second", "0.6", "0.4"), "Mine");
    assert_eq!(pick("Custom", "0.4", "0.5"), "Changed Variant");
    assert_eq!(pick("No Variant", "", "0.6"), "Draft 0.6");
    assert_eq!(pick("No Variant", "", "0.8"), "Test Printer 0.8 nozzle");
    assert_eq!(pick("Custom", "0.4", "1.0"), "Alt Wide");
    assert_eq!(pick("Alt Draft", "0.6", "0.4"), "Custom");
    assert_eq!(
        pick("Alt Printer 0.6 nozzle", "0.6", "1.0"),
        "Alt Printer 1.0 nozzle"
    );
    assert_eq!(pick("Draft 0.6", "0.6", "0.4"), "Draft 0.4");
    assert_eq!(pick("Custom", "0.4", "0.8"), "Test Printer 0.8 nozzle");
    assert_eq!(
        pick("Test Printer 0.4 nozzle", "0.4", "0.6"),
        "Test Printer 0.6 nozzle"
    );
    assert_eq!(
        pick("Test Printer 0.4 nozzle", "0.4", "1.0"),
        "Test Printer 1.0 nozzle"
    );
    assert_eq!(pick("Test Printer 0.4 nozzle", "0.4", "1.2"), "Big Nozzle");
    assert_eq!(
        pick("HF Printer 0.8 HF nozzle", "0.8HF", "0.4"),
        "HF Printer 0.4 nozzle"
    );
    assert_eq!(
        pick("HF Printer 0.4 nozzle", "0.4", "0.8HF"),
        "HF Printer 0.8 HF nozzle"
    );
    assert_eq!(pick("AA User", "0.4", "0.8HF"), "ZZ User");
    assert_eq!(pick("ZZ User", "0.8HF", "0.4"), "AA User");
    assert_eq!(pick("Custom", "0.4", "0.4"), "Custom");
    assert_eq!(pick("Tweak", "0.4", "0.6"), "Wide");
    assert_eq!(pick("Tweak", "0.4", "0.8"), "My Printer 0.8 nozzle");
    assert_eq!(pick("Big Nozzle", "0.4", "1.2"), "Big Nozzle");
    assert_eq!(pick("Big Nozzle", "0.4", "0.4"), "Custom");
    assert_eq!(pick("Big Nozzle", "0.4", "0.6"), "Draft 0.6");
    assert_eq!(pick("Custom", "0.4", "1.2"), "Big Nozzle");
    for selected in ["Custom", "Draft 0.4", "Test Printer 0.4 nozzle"] {
        let picked = pick(selected, "0.4", "0.3");
        let current = CurrentPrinter {
            name: selected,
            printer_variant: "0.4",
        };
        assert_eq!(
            picked,
            catalog.similar_printer_preset("", "0.3", current).unwrap()
        );
    }
}
