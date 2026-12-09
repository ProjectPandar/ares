use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::{
    input,
    support::{Case, native_strings},
};

const STANDARD: &str = "Direct Drive Standard";
const HIGH_FLOW: &str = "Direct Drive High Flow";
const VARIANT: &str = "filament_extruder_variant";

#[tokio::test]
async fn short_variant_vector_defaults_the_second_filament_preset() {
    check(
        "short-variant-distinct",
        false,
        Some(&[HIGH_FLOW]),
        [HIGH_FLOW, STANDARD],
        STANDARD,
    )
    .await;
}

#[tokio::test]
async fn short_variant_vector_keeps_same_name_filament_presets_distinct() {
    check(
        "short-variant-shared",
        true,
        Some(&[HIGH_FLOW]),
        [HIGH_FLOW, STANDARD],
        STANDARD,
    )
    .await;
}

#[tokio::test]
async fn omitted_variant_vector_matches_explicit_standard_entries() {
    check(
        "omitted-variant",
        false,
        None,
        [STANDARD, STANDARD],
        STANDARD,
    )
    .await;
}

#[tokio::test]
async fn complete_variant_vector_preserves_authored_second_entry() {
    check(
        "authored-variant",
        false,
        Some(&[HIGH_FLOW, HIGH_FLOW]),
        [HIGH_FLOW, STANDARD],
        HIGH_FLOW,
    )
    .await;
}

async fn check(
    label: &str,
    shared: bool,
    variants: Option<&[&str]>,
    control: [&str; 2],
    second: &str,
) {
    let mut settings = input::settings("Project Process", "0.2");
    settings["filament_settings_id"] = if shared {
        json!(["Shared Filament", "Shared Filament"])
    } else {
        json!(["First Filament", "Second Filament"])
    };
    settings["filament_colour"] = json!(["#AABBCC", "#332211"]);
    settings["filament_ids"] = json!(["project-pla", "project-pla"]);
    settings["filament_type"] = json!(["PLA", "PLA"]);
    settings["filament_diameter"] = json!(["1.75", "1.75"]);
    settings["nozzle_temperature"] = json!(["219", "219"]);
    settings["different_settings_to_system"] = json!(["", "", "", ""]);
    let mut explicit = settings.clone();
    explicit[VARIANT] = json!(control);
    if let Some(variants) = variants {
        settings[VARIANT] = json!(variants);
    }

    // Separate Native bundles so project-local records from one open cannot affect the other.
    let Some(case) = Case::new(label, settings) else {
        return;
    };
    let control = Case::new(&format!("{label}-explicit"), explicit).unwrap();
    let native = &case.native["projects"][0]["result"];
    let explicit = &control.native["projects"][0]["result"];
    let name = if shared {
        "Shared Filament-1(selection.3mf)"
    } else {
        "First Filament(selection.3mf)"
    };
    let second_name = if shared {
        "Shared Filament(selection.3mf)"
    } else {
        "Second Filament(selection.3mf)"
    };
    assert_eq!(native["filament_presets"], json!([name, second_name]));
    assert_eq!(native["filament_presets"], explicit["filament_presets"]);
    assert_eq!(native["filament"]["selected"]["name"], name);
    assert_eq!(native["filament"]["selected"]["project_local"], true);
    compare_selection(
        &native["filament"],
        &explicit["filament"],
        second_name,
        second,
        "Native",
    );
    assert_eq!(
        native_strings(&record(&native["filament"], second_name)["config"][VARIANT]),
        [second]
    );
    assert_eq!(
        native_strings(&record(&explicit["filament"], second_name)["config"][VARIANT]),
        [STANDARD]
    );
    case.write(
        "native-premise.json",
        &json!({"selected": name, "second_variant": second}),
    );

    let actual = case.api().await.unwrap();
    let explicit = control.api().await.unwrap();
    let actual = &actual["preset_selection"]["filament"];
    compare_selection(
        actual,
        &explicit["preset_selection"]["filament"],
        second_name,
        second,
        "Ares",
    );
    assert_eq!(actual["selected"]["name"], name);
    assert_eq!(actual["selected"]["project_local"], true);
    assert_eq!(
        record(actual, second_name)["config"][VARIANT],
        json!([second])
    );
}

fn record<'a>(collection: &'a Value, name: &str) -> &'a Value {
    collection["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|record| record["name"] == name)
        .unwrap_or_else(|| panic!("missing filament preset {name}"))
}

fn compare_selection(
    actual: &Value,
    explicit: &Value,
    second_name: &str,
    second: &str,
    engine: &str,
) {
    for (label, actual, explicit, expected) in [
        (
            "selected",
            &actual["selected"],
            &explicit["selected"],
            &[][..],
        ),
        ("edited", &actual["edited"], &explicit["edited"], &[][..]),
        (
            "second slot",
            record(actual, second_name),
            record(explicit, second_name),
            if second == STANDARD {
                &[][..]
            } else {
                &[VARIANT][..]
            },
        ),
    ] {
        let actual = actual["config"].as_object().unwrap();
        let explicit = explicit["config"].as_object().unwrap();
        let differences = actual
            .keys()
            .chain(explicit.keys())
            .filter(|&key| actual.get(key) != explicit.get(key))
            .map(String::as_str)
            .collect::<BTreeSet<_>>();
        assert_eq!(
            differences,
            expected.iter().copied().collect(),
            "{engine} {label} config differs from the explicit Standard control"
        );
    }
}
