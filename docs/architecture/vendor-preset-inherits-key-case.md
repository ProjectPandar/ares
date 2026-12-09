# Vendor preset `inherits` key spelling

## Upstream behavior and Rust boundary

For a manifest-backed vendor preset, match the JSON metadata key `inherits`
ASCII case-insensitively. At Orca v2.5.0 pin `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`OrcaSlicer/src/libslic3r/PresetBundle.cpp:8434` reads vendor subfiles with
`load_inherits_to_config=false`. This enables the guarded `ascii_iequals` arm
in `OrcaSlicer/src/libslic3r/Config.cpp:974–975`. `PresetBundle.cpp:8461–8470`
records the parent name; `resolve_vendor_preset` (`:7781–7828`) uses it to
select the base config before overlaying the preset. The parent name is not
case-folded.

In Ares, `crates/ares-core/src/profiles/catalog/source_records.rs:198–210`
uses `ProfileDocument::from_vendor_json` for manifest subfiles. Extend that
vendor decode path in `crates/ares-core/src/profiles/catalog/document.rs`:
`ProfileDocument::inherits` (`:63–64`) currently binds only the exact key.
Canonicalize `inherits` through the manifest child key adapter introduced
for [`name` collisions](vendor-preset-name-key-collision.md). The JSON object
is traversed in `std::map` order and `emplace` keeps the first insertion
under the canonical key (`Config.cpp:940–941,974–975`,
`deps_src/nlohmann/json.hpp:490–510`). Among distinct ASCII-case spellings,
choose the smallest key by raw UTF-8 bytes and discard the other spellings.
For example, `InHeRiTs` wins over `inherits` even when written later in the
file. The existing typed field interprets the winning value before parent
lookup. An absent key means no parent.

This rule covers `inherits` in manifest child profiles. Direct CLI reads
use the other `load_inherits_to_config` mode. Other metadata collisions and
repeated identical JSON keys are deferred.

## Verification

Use the same placed cube and manifest-backed Creality Ender-3 0.4 mm preset
trio for both public CLIs. Keep a lowercase `inherits` link in the explicit
system process leaf so all cases reach the vendor resolver. Vary only the
key spelling in its manifest-only intermediate parent. That intermediate
carries the common process settings but not `layer_height`; the earlier
non-instantiated preset it references supplies `layer_height=0.21`. Without
that link the layer height is `0.20`. Do not use `include` in this fixture.

Run Native first in both official and seeded lanes. The witness uses
`InHeRiTs` on the intermediate. The controls use lowercase `inherits` with
the same target or omit the key. Compare full G-code after removing only the
generator banner and compare `result.json` with the existing elapsed-time
normalization. All invocations must succeed. On base `a77bcfcea6`, the
witness is `0.21` Native versus `0.20` Ares, while both controls match. After
the fix the witness must match Native and the lowercase control at `0.21`;
the absent control must still match at `0.20`.

For the collision witness on `d61c9e0959`, stage two valid parents. Write
`inherits` for the 0.22 mm parent first and `InHeRiTs` for the 0.21 mm parent
last. Native selects the 0.21 mm parent and base Ares selects the 0.22 mm
parent. The single-key 0.22 mm control and all three existing controls must
match in both lanes. After the fix the collision must also match Native in
both lanes on exit status and both full normalized outputs.
