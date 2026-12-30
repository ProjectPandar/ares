//! Browser-facing WASM search binding over the settings catalog JSON.

const CATALOG: &str = include_str!("../../ares-core/tests/fixtures/settings-search-catalog.json");

#[test]
fn wasm_search_binding_returns_scored_marked_results() {
    let json = ares_wasm::search_settings_text(CATALOG, "Ativate", "expert", "all").unwrap();
    let rows: serde_json::Value = serde_json::from_str(&json).unwrap();
    let first = &rows[0];
    assert_eq!(first["key"], "activate_air_filtration");
    assert_eq!(first["score"], 788);
    assert_eq!(
        first["marked"],
        "Exh<b>a</b>ust fan : Ac<b>tivate</b> air filtration"
    );
    assert_eq!(first["page"], "Cooling");
    assert_eq!(rows.as_array().unwrap().len(), 3);
    assert!(ares_wasm::search_settings_text(CATALOG, "   ", "expert", "all").unwrap() == "[]");
    assert!(ares_wasm::search_settings_text(CATALOG, "x", "bogus", "all").is_err());
}
