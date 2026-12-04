# Dispatch legacy scalar options by destination type

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/libslic3r/`:

- `Config.cpp:985–987` sends an authored preset JSON string to `ConfigBase::set_deserialize`. `Config.cpp:600–622` applies `handle_legacy` first and forwards the resulting key and value to `set_deserialize_raw`; `Config.cpp:686` calls the resulting option's `deserialize`. `PrintConfig.cpp:12620–12646` validates the deserialized option value, not the original string.
- `PrintConfig.cpp:9910–9913` renames `sparse_infill_anchor` and `sparse_infill_anchor_max` to `infill_anchor` and `infill_anchor_max` without changing the value. Both destinations are `coFloatOrPercent` (`PrintConfig.cpp:4960,4988`).
- `Config.hpp:1381–1391` extracts a `double` with `std::istringstream`. In the C locale, extraction reads a valid numeric prefix without requiring end of input: `.` is the decimal point; `,` is not. The percent flag comes from a `%` anywhere in the original string, not just after the number. Thus `"2,5"` means absolute `2`, whereas `"2,5% suffix"` means `2%`. No successful value is assigned on failed extraction; a missing number, incomplete exponent, or overflow is not a shorter valid prefix or a default.

The same dispatch applies to other numeric destinations already in the legacy table, for example:

| Legacy key | Destination and type (`PrintConfig.cpp`) | Extraction (`Config.hpp`) |
| --- | --- | --- |
| `extruder_clearance_max_radius` | `extruder_clearance_radius`, `coFloat` (`:9978–9979,2840`) | Floating-point prefix (`:844–853`) |
| `support_material_enforce_layers` | `enforce_support_layers`, `coInt` (`:9807–9808,7424`) | Signed integer prefix (`:1040–1049`) |
| `tpms_interior_density` | `adaptive_infill_interior_density`, `coPercent` (`:9767–9768,3765`) | Floating-point prefix; `%` optional on input (`:1262–1272`) |

These are existing renames, not new aliases. Boolean renames such as `enable_wipe_tower` already read an exact `0` or `1` from the first trimmed comma item, not a numeric prefix (`Config.hpp:1928–1949`). Enum and string destinations do not need numeric normalization.

## Rust destination

Two paths under `crates/ares-core/src/` must bind the same value:

- `options/typed_legacy/project/lexical.rs::assign` performs typed assignment after legacy conversion. The authored alias bypasses the known-key preset scalar decoder; the legacy assignment currently normalizes only joined arrays before feeding the typed builder.
- `project/raw_settings.rs:54–56::normalize_legacy_scalar` projects the same legacy string for loaded-config validation and footer serialization. It currently replaces the key but leaves the source token intact. Bind the numeric token before validation so the range loop receives the same value that the typed builder sees.

Both paths share one helper that selects numeric extraction by the registry destination type after a legacy rename, reusing `json_deserialize::scalar_token`. The typed deserializer still enforces representability. Failed extraction is not a value or a default. Keep array encoding, vector dispatch, enum substitution, nonnumeric scalar semantics, and legacy transform order unchanged.

This does not relax public typed DTOs or standalone known-key decoding, or change the validation predicates. Preset inheritance and precedence, legacy rule data, string escaping, and additional vector semantics are outside this slice. Do not emulate undefined behavior or introduce locale-dependent parsing.

## Observable acceptance

Run the same stock profile inputs and synthetic 20 mm cube through the public CLI with official and seeded OrcaSlicer references:

- **Legacy input:** Prusa MINIIS 0.25 nozzle, `0.12mm Standard @MINIIS`, and `Generic PLA @Prusa MINIIS 0.25`. Keep the authored inheritance through `process_detail_miniis` to `Prusa/process/process_common_miniis.json`, where `sparse_infill_anchor` is the string `"2,5"`. OrcaSlicer already slices it and emits `infill_anchor = 2`; Ares must slice it and emit the same absolute value. Do not clean, replace, or pre-resolve the legacy value in the fixture.
- **Stock control:** Prusa MK4S 0.4 nozzle, `0.20mm SPEED @MK4S 0.4`, and `Generic PLA @Prusa MK4S`. The process inherits the existing canonical `infill_anchor: "2"` from `Prusa/process/process_common_mk4s.json`. Preserve its successful slice and identical anchor footer.

Require successful exits and ordered whole-file G-code equality for each case in each reference mode, using the existing generator/timestamp normalization only. Also exercise a directly authored legacy scalar with a nonterminal `%` and representative numeric aliases of the other destination kinds through a public preset or project load, so neither stock-only handling nor pre-renaming in the catalog can satisfy the contract.
