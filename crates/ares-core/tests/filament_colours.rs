//! Official filament colour library (`EncodedFilament.cpp`, OrcaSlicer 2.5.5).
use ares_core::filament_colour_library_json;
use serde_json::Value;

const CODES: &str = r##"{
  "data": [
    {
      "fila_id": "GFB02", "fila_type": "Probe", "fila_color_code": "s-white",
      "fila_color_type": "单色", "fila_color": ["#ffffffff"],
      "fila_color_name": {"en": "White", "zh": "白色", "de": "Weiß"}
    },
    {
      "fila_id": "GFB02", "fila_type": "Probe", "fila_color_code": "s-red",
      "fila_color_type": "单色", "fila_color": ["#ff0000ff"],
      "fila_color_name": {"en": "Red"}
    },
    {
      "fila_id": "GFB02", "fila_type": "Probe", "fila_color_code": "s-red-duplicate",
      "fila_color_type": "单色", "fila_color": ["#ff0000ff"],
      "fila_color_name": {"en": "Second Red"}
    },
    {
      "fila_id": "GFB02", "fila_type": "Probe", "fila_color_code": "s-blue",
      "fila_color_type": "单色", "fila_color": ["#0000ffff"],
      "fila_color_name": {"en": "Blue"}
    },
    {
      "fila_id": "GFB02", "fila_type": "Probe", "fila_color_code": "s-no-type",
      "fila_color": ["#123456"],
      "fila_color_name": {"en": "Hex6"}
    },
    {
      "fila_id": "GFB02", "fila_type": "Probe", "fila_color_code": "s-unknown-type",
      "fila_color_type": "金属色", "fila_color": ["#777777ff"]
    },
    {
      "fila_id": "GFB02", "fila_type": "Probe", "fila_color_code": "m-dupe",
      "fila_color_type": "多拼色", "fila_color": ["#00ff00ff", "#00ff00ff"]
    },
    {
      "fila_id": "GFB02", "fila_type": "Probe", "fila_color_code": "m-alpha",
      "fila_color_type": "多拼色", "fila_color": ["#ff0000ff", "#ff000080"]
    },
    {
      "fila_id": "GFB02", "fila_type": "Probe", "fila_color_code": "m-rg",
      "fila_color_type": "多拼色", "fila_color": ["#00ff00ff", "#ff0000ff"],
      "fila_color_name": {"en": "Multi RG", "zh": "多色"}
    },
    {
      "fila_id": "GFB02", "fila_type": "Probe", "fila_color_code": "g-rb",
      "fila_color_type": "渐变色", "fila_color": ["#0000ffff", "#ff0000ff"],
      "fila_color_name": {"en": "Rainbow"}
    },
    {
      "fila_id": "GFB02", "fila_type": "Probe", "fila_color_code": "s-rgb",
      "fila_color_type": "单色", "fila_color": ["#0000ffff", "#00ff00ff", "#ff0000ff"]
    },
    {
      "fila_id": "GFB02", "fila_type": "Probe", "fila_color_code": "m-four",
      "fila_color_type": "多拼色",
      "fila_color": ["#ffffffff", "#000000ff", "#ff0000ff", "#00ff00ff"]
    },
    {
      "fila_id": "GFB02", "fila_type": "Probe", "fila_color_code": "skip-empty",
      "fila_color_type": "单色", "fila_color": []
    },
    {
      "fila_id": "GFB02", "fila_type": "Probe", "fila_color_code": "skip-short",
      "fila_color_type": "单色", "fila_color": ["#0", "#FF"]
    },
    {
      "fila_id": "GFA00", "fila_type": "PLA Basic", "fila_color_code": "fallback-black",
      "fila_color_type": "单色", "fila_color": ["#000000ff"],
      "fila_color_name": {"en": "Fallback Black", "zh": "回退黑"}
    }
  ]
}"##;

const BAMBU_IDS: &str = r#"{
  "filaments": {
    "OFblue": {"bambu_id": "GFB02", "name": "Probe Blue", "type": "PLA", "vendor": "Probe"},
    "OFmissing": {"bambu_id": "GFNOPE"},
    "OFfallback": {"bambu_id": "GFA00"}
  }
}"#;

fn table(codes: &str, bambu: &str) -> Value {
    serde_json::from_str(&filament_colour_library_json(codes, bambu)).unwrap()
}

fn codes_of(row: &Value) -> Vec<&str> {
    row.as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["code"].as_str().unwrap())
        .collect()
}

#[test]
fn fixture_applies_skips_first_wins_type_hsv_order_names_and_alpha() {
    let value = table(CODES, BAMBU_IDS);
    assert_eq!(value["fallback"], "GFA00");
    assert_eq!(value["translate"]["OFblue"], "GFB02");
    assert_eq!(value["translate"]["OFmissing"], "GFNOPE");
    assert_eq!(value["translate"]["OFfallback"], "GFA00");
    assert_eq!(value["ids"].as_object().unwrap().len(), 2);

    let rows = &value["ids"]["GFB02"];
    assert_eq!(
        codes_of(rows),
        [
            "s-unknown-type",
            "s-white",
            "s-red",
            "s-no-type",
            "s-blue",
            "m-dupe",
            "m-alpha",
            "m-rg",
            "g-rb",
            "s-rgb",
            "m-four",
        ]
    );
    assert_eq!(rows[0]["colors"], serde_json::json!(["#777777ff"]));
    let red = &rows[2];
    assert_eq!(red["filamentType"], "Probe");
    assert_eq!(red["colorType"], "single");
    assert_eq!(red["colors"], serde_json::json!(["#ff0000ff"]));
    assert_eq!(red["names"], serde_json::json!({"en": "Red"}));
    assert_eq!(rows[4]["colors"], serde_json::json!(["#0000ffff"]));
    assert_eq!(rows[3]["colors"], serde_json::json!(["#123456ff"]));
    assert_eq!(rows[3]["colorType"], "single");
    assert_eq!(rows[0]["colorType"], "single");
    assert_eq!(rows[3]["names"], serde_json::json!({"en": "Hex6"}));
    assert_eq!(rows[0]["names"], serde_json::json!({}));
    // m-dupe keeps the multi type but the duplicate colour collapses to one.
    assert_eq!(rows[5]["colorType"], "multi");
    assert_eq!(rows[5]["colors"], serde_json::json!(["#00ff00ff"]));
    // Equal HSV sorts by alpha; the sorted set is written, not the JSON order.
    assert_eq!(
        rows[6]["colors"],
        serde_json::json!(["#ff000080", "#ff0000ff"])
    );
    assert_eq!(
        rows[7]["colors"],
        serde_json::json!(["#ff0000ff", "#00ff00ff"])
    );
    assert_eq!(
        rows[7]["names"],
        serde_json::json!({"en": "Multi RG", "zh": "多色"})
    );
    assert_eq!(rows[8]["colorType"], "gradient");
    assert_eq!(
        rows[8]["colors"],
        serde_json::json!(["#ff0000ff", "#0000ffff"])
    );
    assert_eq!(
        rows[9]["colors"],
        serde_json::json!(["#ff0000ff", "#00ff00ff", "#0000ffff"])
    );
    assert_eq!(rows[10]["colorType"], "multi");
    assert_eq!(
        rows[10]["colors"],
        serde_json::json!(["#000000ff", "#ffffffff", "#ff0000ff", "#00ff00ff"])
    );
    assert_eq!(
        rows[1]["names"],
        serde_json::json!({"de": "Weiß", "en": "White", "zh": "白色"})
    );

    let fallback = &value["ids"]["GFA00"];
    assert_eq!(codes_of(fallback), ["fallback-black"]);
    assert_eq!(fallback[0]["filamentType"], "PLA Basic");
}

#[test]
fn missing_or_broken_inputs_leave_the_table_empty() {
    let value = table(r#"{"other": []}"#, BAMBU_IDS);
    assert_eq!(value["ids"], serde_json::json!({}));
    assert_eq!(value["translate"]["OFblue"], "GFB02");
    assert_eq!(value["fallback"], "GFA00");

    let value = table("not json", "also not json");
    assert_eq!(value["ids"], serde_json::json!({}));
    assert_eq!(value["translate"], serde_json::json!({}));
    assert_eq!(value["fallback"], "GFA00");

    let value = table(
        r##"{"data": [{"fila_id": "GFB02", "fila_color": ["#ff0000ff"]} ]} trailing"##,
        "",
    );
    assert_eq!(value["ids"], serde_json::json!({}));
}

#[test]
fn full_2_5_5_file_matches_the_original_query_probe() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../OrcaSlicer/resources");
    let codes =
        std::fs::read_to_string(root.join("profiles/BBL/filament/filaments_color_codes.json"))
            .unwrap();
    let bambu = std::fs::read_to_string(root.join("printers/bambu_filament_ids.json")).unwrap();
    let value = table(&codes, &bambu);
    let oracle: Value = serde_json::from_str(include_str!("filament_colours/probe.json")).unwrap();
    assert_eq!(value["ids"], oracle["ids"]);
    let ids = value["ids"].as_object().unwrap();
    assert_eq!(ids.len(), 46);
    assert_eq!(
        ids.values()
            .map(|rows| rows.as_array().unwrap().len())
            .sum::<usize>(),
        318
    );
    assert_eq!(value["translate"].as_object().unwrap().len(), 100);
    assert_eq!(value["fallback"], "GFA00");
}
