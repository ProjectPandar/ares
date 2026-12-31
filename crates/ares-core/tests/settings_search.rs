//! Settings search witnesses from the detached 2.5.5 oracle probe
//! (`tools/chain-probe/settings-search.nix`): fts_fuzzy_match score/marks, label
//! composition, mode/type filtering, duplicate categories and extruder expansion.

use serde_json::Value;

const CATALOG: &str = include_str!("fixtures/settings-search-catalog.json");

fn search(query: &str, mode: &str, kind: &str) -> Vec<Value> {
    let json = ares_core::search_settings(CATALOG, query, mode, kind).unwrap();
    serde_json::from_str(&json).unwrap()
}

fn row(value: &Value) -> (&str, &str, &str, &str, i64, &str, Option<u64>) {
    (
        value["key"].as_str().unwrap(),
        value["kind"].as_str().unwrap(),
        value["label"].as_str().unwrap(),
        value["marked"].as_str().unwrap(),
        value["score"].as_i64().unwrap(),
        value["category"].as_str().unwrap(),
        value["extruderIndex"].as_u64(),
    )
}

#[test]
fn oracle_probe_scores_order_and_marks() {
    let rows = search("Activate", "expert", "all");
    assert_eq!(
        rows.iter()
            .map(row)
            .map(|r| (r.0, r.1, r.3, r.4))
            .collect::<Vec<_>>(),
        vec![
            (
                "activate_air_filtration",
                "filament",
                "Exhaust fan : <b>Activate</b> air filtration",
                1475
            ),
            (
                "activate_chamber_temp_control",
                "filament",
                "Print chamber temperature : <b>Activate</b> temperature control",
                1470
            ),
            (
                "overhang_fan_threshold",
                "filament",
                "Part cooling fan : Overhang cooling <b>activat</b>ion thr<b>e</b>shold",
                1101
            ),
        ]
    );
    let typo = search("Ativate", "expert", "all");
    assert_eq!(
        typo.iter()
            .map(row)
            .map(|r| (r.0, r.4, r.3))
            .collect::<Vec<_>>(),
        vec![
            (
                "activate_air_filtration",
                788,
                "Exh<b>a</b>ust fan : Ac<b>tivate</b> air filtration"
            ),
            (
                "activate_chamber_temp_control",
                780,
                "Print chamber temperature : <b>A</b>c<b>tivate</b> temperature control"
            ),
            (
                "overhang_fan_threshold",
                550,
                "Part cooling fan : Overh<b>a</b>ng cooling ac<b>tivat</b>ion thr<b>e</b>shold"
            ),
        ]
    );
    let multi = search("layer height", "simple", "all");
    assert_eq!(
        multi.iter().map(row).collect::<Vec<_>>(),
        vec![
            (
                "initial_layer_print_height",
                "process",
                "Layer height : First layer height",
                "Layer height : First <b>layer height</b>",
                3018,
                "Quality",
                None
            ),
            (
                "layer_height",
                "process",
                "Layer height",
                "<b>Layer height</b>",
                2990,
                "Quality",
                None
            ),
        ]
    );
    let initials = search("lb", "expert", "all");
    assert_eq!(
        initials
            .iter()
            .map(row)
            .map(|r| (r.0, r.4, r.5))
            .collect::<Vec<_>>(),
        vec![("dup_a", 93, "Page A"), ("dup_b", 93, "Page B")]
    );
    assert_eq!(
        initials[0]["marked"],
        "Page A : Group A : Shared <b>l</b>a<b>b</b>el"
    );
}

#[test]
fn modes_types_empty_whitespace_and_duplicates() {
    let simple = search("Activate", "simple", "all");
    assert_eq!(
        simple.iter().map(row).map(|r| r.0).collect::<Vec<_>>(),
        ["activate_air_filtration", "activate_chamber_temp_control"]
    );
    let filament = search("Activate", "expert", "filament");
    assert_eq!(filament.len(), 3);
    assert!(filament.iter().all(|item| item["kind"] == "filament"));
    assert!(search("Activate", "expert", "printer").is_empty());

    let full = search("", "simple", "all");
    assert_eq!(full.len(), 11);
    assert_eq!(
        full.iter().map(row).map(|r| (r.0, r.4)).collect::<Vec<_>>(),
        vec![
            ("activate_air_filtration", 0),
            ("activate_chamber_temp_control", 0),
            ("initial_layer_print_height", 0),
            ("layer_height", 0),
            ("nozzle_temperature_range_high", 0),
            ("seam_position", 0),
            ("dup_a", 0),
            ("dup_b", 0),
            ("sparse_infill_density", 0),
            ("wall_loops", 0),
            ("accent", 0),
        ]
    );
    assert!(full.iter().all(|item| item["marked"] == item["label"]));
    assert!(search("   ", "expert", "all").is_empty());
    assert!(search("zzz", "expert", "all").is_empty());

    let duplicate = search("Shared", "simple", "all");
    assert_eq!(
        duplicate
            .iter()
            .map(row)
            .map(|r| (r.0, r.2, r.3, r.5))
            .collect::<Vec<_>>(),
        vec![
            (
                "dup_a",
                "Page A : Group A : Shared label",
                "Page A : Group A : <b>Shared</b> label",
                "Page A"
            ),
            (
                "dup_b",
                "Page B : Group A : Shared label",
                "Page B : Group A : <b>Shared</b> label",
                "Page B"
            ),
        ]
    );
}

#[test]
fn extruder_entries_and_unicode_folding() {
    let nozzle = search("nozzle", "expert", "printer");
    assert_eq!(
        nozzle.iter().map(row).collect::<Vec<_>>(),
        vec![
            (
                "nozzle_diameter",
                "printer",
                "Extruder 1 : Basic information : Nozzle diameter",
                "Extruder 1 : Basic information : <b>Nozzle</b> diameter",
                792,
                "Extruder 1",
                Some(0)
            ),
            (
                "nozzle_diameter",
                "printer",
                "Extruder 2 : Basic information : Nozzle diameter",
                "Extruder 2 : Basic information : <b>Nozzle</b> diameter",
                792,
                "Extruder 2",
                Some(1)
            ),
        ]
    );
    let accent = search("uber", "expert", "all");
    assert_eq!(
        accent
            .iter()
            .map(row)
            .map(|r| (r.0, r.4, r.3))
            .collect::<Vec<_>>(),
        vec![
            ("accent", 378, "Accent : <b>Über</b>hang Größe"),
            (
                "nozzle_diameter",
                137,
                "Extr<b>u</b>der 1 : <b>B</b>asic information : Nozzle diamet<b>er</b>"
            ),
            (
                "nozzle_diameter",
                137,
                "Extr<b>u</b>der 2 : <b>B</b>asic information : Nozzle diamet<b>er</b>"
            ),
        ]
    );
    assert_eq!(
        search("über", "expert", "all")
            .iter()
            .map(row)
            .map(|r| (r.0, r.4, r.3))
            .collect::<Vec<_>>(),
        vec![("accent", 378, "Accent : <b>Über</b>hang Größe")]
    );
}
