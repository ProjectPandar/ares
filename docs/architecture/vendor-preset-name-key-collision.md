# Vendor preset `name` key collisions

This extends the [single-spelling rule](vendor-preset-name-key-case.md) to manifest child profiles that contain distinct ASCII-case spellings of `name`.

## Upstream rule

At OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`, the vendor loader calls `ConfigBase::load_from_json` and reads its canonical `name` as the entry identity (`PresetBundle.cpp:8434–8449`). The loader walks the parsed JSON object in `std::map` order, compares keys with `ascii_iequals`, and uses `emplace` to keep the first value inserted under `name` (`Config.cpp:940–951`, `deps_src/nlohmann/json_fwd.hpp:22–34`, `deps_src/nlohmann/json.hpp:490–510`). That identity is used by the include lookup (`PresetBundle.cpp:7829–7837`).

When multiple distinct spellings match `name`, select the key that sorts first by raw UTF-8 bytes, independent of textual member order. Consume every other spelling in that group. For example, `NaMe` wins over `name` in either order, and `NAME` wins over `NaMe` when both are present. Interpret the winning value through the existing `name` field.

## Rust boundary

Replace the single-variant fallback for `name` in `ProfileDocument::from_vendor_json` (`crates/ares-core/src/profiles/catalog/document.rs:248–262`) with canonicalization before typed admission. `LoadedPresetSources::add_vendor_manifest` supplies the raw manifest child bytes at this boundary. The resolved name flows into the existing catalog and include lookup. Manifest row names and source identities continue to come from their existing inputs.

Other metadata keys, repeated identical JSON members, manifest index parsing, flat CLI imports, embedded project metadata, and the `project_settings` value's special side effects are deferred.

## Verification

Use the manifest-backed Creality Ender-3 0.4 mm cube fixture. Its process includes a template with `layer_height=0.21`, and the manifest row name differs from the included name. In one witness, write `name` before `NaMe` and give `NaMe` the included name. In a second witness, write `NaMe` before `NAME` and give `NAME` the included name. The other spelling in each witness carries a different name. Keep the existing single lowercase and mixed-case controls.

Run Native first in `parity-official` and `parity-seeded`. Native succeeds and emits 0.21 mm G-code in all four cases. At the base, Ares cannot include the template in either witness and matches Native on both controls. Once fixed, compare exit statuses, the complete `result.json` with only the existing timing normalization, and the whole G-code with only generator banners removed. Retain the inputs and outputs from each lane.
