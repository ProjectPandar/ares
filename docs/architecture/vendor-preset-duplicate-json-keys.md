# Repeated JSON keys in vendor preset subfiles

## Upstream rule

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) reads manifest child files through `ConfigBase::load_from_json` with `load_inherits_to_config=false` (`PresetBundle.cpp:8434`). The JSON DOM is parsed before the metadata and option loop (`Config.cpp:932–941`). The vendored `json_sax_dom_parser::key` gets the object slot via `operator[]`, and `handle_value` assigns the next value to that slot (`deps_src/nlohmann/detail/input/json_sax.hpp:233–238,291–312`). Repeating an identical key replaces its entire earlier value, regardless of the key's meaning. Only the last value reaches metadata and option decoding.

That rule comes **before** case-insensitive selection. Distinct case spellings still occupy separate DOM slots. In the metadata loop, `std::map` traversal and canonical `emplace` keep the bytewise-first spelling (`Config.cpp:940–951,971–980`). For example, in `"InClUdE": ["A"], "include": ["B"], "InClUdE": ["C"]`, the selected value is `["C"]`, not `["A"]` or `["B"]`.

## Ares boundary

Apply normal last-value JSON object parsing at `ProfileDocument::from_vendor_json` (`crates/ares-core/src/profiles/catalog/document.rs`), called by `LoadedPresetSources::add_vendor_manifest` for raw manifest children (`crates/ares-core/src/profiles/catalog/source_records.rs:218–230`). Resolve repeated exact keys before typed decoding and before the existing canonicalization of `name`, `inherits`, `include`, and `instantiation`. Replace the `duplicate_exact` rejection at that boundary; do not special-case an option or reserved field. Validate the surviving value through the existing field or option parser. Do not fold ordinary keys, reorder arrays, or merge repeated member values.

This supersedes the exact-duplicate deferral in the vendor spelling rules without changing [distinct-spelling collision precedence](vendor-preset-include-key-case.md). BOM handling and typed validation remain. Manifest indexes, flat `--load-settings`/`--load-filaments` files, user files, vendor envelopes, and embedded 3MF settings are outside this boundary.

## Verification

Slice a placed Ender-3 0.4 mm cube with a manifest-backed preset trio. Set two lowercase members on a manifest-only intermediate, not on the CLI-loaded leaf. One witness repeats `include` with different template arrays. A second repeats `inherits` with different parent names. In both, the first link supplies 0.22 mm and the last supplies 0.21 mm. Exercise each link alone as a control.

Run pinned Native first in official and seeded lanes. Native must accept both duplicate inputs and match the corresponding 0.21 mm last-only controls on whole normalized G-code and `result.json`. The 0.22 mm first-only controls must produce different output. On base `3ed642a623`, Ares exits 1 without either output for both duplicate inputs; all four single-member controls already match Native. After the fix the two duplicate inputs must match Native on exit status and both complete outputs, with only the existing generator-banner and wall-clock normalization. Keep the existing distinct-case collisions in the regression set.
