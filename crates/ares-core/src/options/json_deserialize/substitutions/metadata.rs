//! `Config.cpp:939-980` preset metadata keys, matched ASCII case-insensitively.

const KEYS: [&str; 10] = [
    "version",
    "name",
    "url",
    "type",
    "setting_id",
    "filament_id",
    "from",
    "description",
    "instantiation",
    "renamed_from",
];

/// The skipped key is accepted with any JSON type (`Config.cpp:945-947`).
pub(super) fn is_skipped(key: &str) -> bool {
    key.eq_ignore_ascii_case("is_custom_defined")
}

/// Returns the canonical metadata key. Every other metadata value is read as
/// `std::string`, so a non-string value throws inside `load_from_json`.
pub(super) fn canonical_key(key: &str) -> Option<&'static str> {
    KEYS.iter()
        .copied()
        .find(|name| key.eq_ignore_ascii_case(name))
}
