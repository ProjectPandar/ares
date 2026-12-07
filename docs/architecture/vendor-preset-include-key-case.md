# Vendor preset `include` key spelling

## Upstream behavior and Rust boundary

For a manifest-backed vendor preset, match the JSON metadata key `include`
ASCII case-insensitively. At Orca v2.5.0 pin `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`OrcaSlicer/src/libslic3r/PresetBundle.cpp:8434` reads vendor subfiles with
`load_inherits_to_config=false`. This enables the guarded `ascii_iequals` arm
in `OrcaSlicer/src/libslic3r/Config.cpp:977–978`. `PresetBundle.cpp:8472–8480`
reads the template names; `PresetBundle.cpp:7828–7839` applies the ordered
include diffs over the resolved parent and then overlays the leaf's own keys.
Only the metadata key is case-insensitive, not template names or option keys.

The Ares boundary is vendor subfile decoding before the existing catalog
resolver sees the document. The manifest-backed CLI path decodes subfiles in
`crates/ares-core/src/profiles/catalog/source_records.rs:198–210` using
`ProfileDocument::from_vendor_json` in
`crates/ares-core/src/profiles/catalog/document.rs`. The selected `include`
spelling feeds the existing scalar or list decoder. An absent key means no
includes.

Resolve collisions between distinct spellings of `include` with the same
manifest key selection used by `name` and `inherits`. Orca traverses the
parsed JSON object in `std::map` order and keeps the first canonical insertion
with `emplace` (`Config.cpp:940–941,977–978`,
`deps_src/nlohmann/json.hpp:490–510`). The bytewise-first key supplies the
entire value, including its list order. Consume all other spellings in the
same group. This slice covers distinct spellings in manifest subfiles.

## Verification

Use the same placed cube and manifest-backed Creality Ender-3 0.4 mm preset
trio for both public CLIs. Keep the system process's lowercase `inherits`,
remove its authored `layer_height`, and register a non-instantiated template
before it in the vendor manifest. The template supplies `layer_height=0.21`;
without the template the process inherits `0.20`.

Run Native first in both official and seeded lanes. The witness is the
non-empty template array under `InClUdE`. The controls put the same array
under `include` or omit the member. Compare full G-code after removing only
the generator banner and compare `result.json` with the existing elapsed-time
normalization. All invocations must succeed. On base `faa9d01f9f`, the witness
produces `0.21` in Native versus `0.20` in Ares, while both controls match.
After the fix the witness must match Native and the lowercase control at
`0.21`; the absent control must still match at `0.20`.

On `1d122d45c9`, give the process two valid template links. `InClUdE` names
the 0.21 mm template and `include` names the 0.22 mm template. Native selects
0.21 mm and base Ares selects 0.22 mm. The added 0.22 mm single-key control
and the existing controls agree in both lanes. After the fix, the collision
must match Native on exit status, the full normalized report, and the whole
normalized G-code in both lanes.
