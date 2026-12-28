# Preset Non-Nullable Nil Values

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Config.hpp:945-949,1126-1129,1466-1470,2277-2280`: `ConfigOptionFloatsTempl`, `ConfigOptionIntsTempl`, `ConfigOptionFloatsOrPercents` and `ConfigOptionEnumsTempl` throw `Deserializing nil into a non-nullable object` for a `nil` element when the vector is not nullable; nullable kinds keep `nil`.
- `Config.cpp:1166-1169`: `ConfigBase::load_from_json` catches the exception and records the reason; `OrcaSlicer.cpp:2218-2222` returns `CLI_CONFIG_FILE_ERROR` before `resolve_preset`.

## Rust Destination Boundary
- `crates/ares-core/src/options/json_deserialize/substitutions.rs`: shared non-nullable vector `nil` check over the same comma wire used by preset loading.
- `crates/ares-core/src/profiles/load_settings/sanitize.rs::load_field`: reject the document during the `load_from_json` scalar pass, before resolution and before any bundle fallback, while nullable vectors and valid nullable `nil` values continue.

## Included and Deferred Behavior
- **Included:** Non-nullable vector `nil` rejection for ints, floats, floats-or-percents, percents, bools, and enums on direct and user-preset routes; valid nullable vectors remain accepted.
- **Deferred:** Native's crash on a direct `from: User` filament without `inherits` (unrelated to `nil` values).
