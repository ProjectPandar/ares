# Vendor preset `instantiation` key spelling

## Upstream behavior and Rust boundary

For a manifest-backed vendor preset, match the JSON metadata key
`instantiation` ASCII case-insensitively. At Orca v2.5.0 pin
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`OrcaSlicer/src/libslic3r/PresetBundle.cpp:8434` reads vendor subfiles with
`load_inherits_to_config=false`. The metadata dispatch in
`OrcaSlicer/src/libslic3r/Config.cpp:971` uses `ascii_iequals` for
`BBL_JSON_KEY_INSTANTIATION`. `PresetBundle.cpp:8441–8454` records and
validates the canonical value. `PresetBundle.cpp:7828–7839,7844–7856`
uses `instantiation=false` to make a profile available as an include-only
template before applying it to the leaf.

The Ares boundary is the manifest subfile decoder before catalog resolution.
`crates/ares-core/src/profiles/catalog/source_records.rs:198–210` decodes
those files with `ProfileDocument::from_vendor_json` in
`crates/ares-core/src/profiles/catalog/document.rs`. The selected spelling
feeds the typed `instantiation` field before template availability is resolved.

Resolve collisions between distinct spellings of `instantiation` with the
same manifest key selection used by `name` and `inherits`. The first
spelling in parsed `std::map` order supplies the value because `emplace`
keeps the first canonical insertion (`Config.cpp:940–941,971–972`,
`deps_src/nlohmann/json.hpp:490–510`). Consume the other spellings and decode
the winning value through the existing field.

The `from` key and the other ordinary metadata cases in the same
case-insensitive `Config.cpp` dispatch loop (`Config.cpp:957–971`) are
**deferred here** unless already covered by a separately accepted slice.
This premise measured only vendor `instantiation`; it does not claim new
vendor parity for mixed-case `from`, `version`, `name`, `type`,
`setting_id`, `filament_id`, `description`, or `renamed_from`. The accepted
vendor `include` and `inherits` slices remain separate. Direct CLI parsing,
user-preset include handling, preset admission, and metadata collisions beyond
the stated `instantiation` rule are deferred.

## Verification

Use the same placed cube and manifest-backed Creality Ender-3 0.4 mm preset
trio for both public CLIs. The process leaf uses a lowercase `include` for a
non-instantiated template in the witness and lowercase control. The template
supplies `layer_height=0.21`.

Run Native first in both official and seeded lanes. The witness spells the
template flag `InStAnTiAtIoN=false`. The first control uses exact lowercase
`instantiation=false`; the second omits the template and the leaf include.
The lowercase and absent controls must remain successful. Compare full G-code
after removing only the generator banner and compare `result.json` with the
existing elapsed-time normalization. All successful invocations must have
return code 0.

On base `259c26878ee7f32a2631b52ab47bd9b765760dcc`, Native recognizes the
mixed-case witness and produces 0.21 mm, while Ares rejects the include with
an unavailable-template error. The lowercase control produces 0.21 mm in
both engines and the absent control produces 0.20 mm in both. After the fix,
the witness must match Native and the lowercase control; the absent control
must remain unchanged.

On `1d122d45c9`, give the included template `InStAnTiAtIoN="false"` and
`instantiation="true"`. Native accepts the template and produces 0.21 mm.
Base Ares rejects the include and exits 1 without producing either artifact.
After the fix, match Native and the `false` single-key controls on exit
status, the full normalized report, and the whole normalized G-code in both
lanes.
