#[path = "support/configdef_dump_cache.rs"]
mod configdef_dump_cache;

use std::fs;
use std::path::Path;

use serde_json::json;

fn compare_metadata(key: &str) {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = std::env::var_os("ARES_ENUM_ARTIFACTS")
        .expect("set ARES_ENUM_ARTIFACTS to a fresh directory");
    let work = Path::new(&root).join(key);
    fs::create_dir_all(&work).unwrap();
    let (generated, actual) = configdef_dump_cache::load_configdef_and_public(&repo, &work);
    let source = generated["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["key"] == key)
        .unwrap();
    let observed = actual["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["key"] == key)
        .unwrap();
    fs::write(
        work.join("comparison.json"),
        serde_json::to_vec_pretty(&json!({"key": key, "expected": source, "actual": observed}))
            .unwrap(),
    )
    .unwrap();
    for field in [
        "enum_values",
        "enum_labels",
        "enum_keys",
        "label",
        "full_label",
        "tooltip",
        "sidetext",
        "category",
    ] {
        assert_eq!(observed[field], source[field], "{key}.{field}");
    }
}

macro_rules! metadata_cases {
    ($($key:ident;)*) => {$(
        #[test]
        fn $key() {
            compare_metadata(stringify!($key));
        }
    )*};
}

metadata_cases! {
    bottom_surface_pattern;
    brim_type;
    filament_map_mode;
    host_type;
    internal_solid_infill_pattern;
    ironing_type;
    nozzle_type;
    print_order;
    printer_structure;
    sparse_infill_pattern;
    support_interface_pattern;
    top_surface_pattern;
}
