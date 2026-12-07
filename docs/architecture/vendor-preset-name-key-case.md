# Vendor preset `name` key spelling

## Upstream behavior and Rust boundary

A manifest-backed vendor preset’s JSON `name` key matches ASCII
case-insensitively. At OrcaSlicer v2.5.0 pin
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`, the CLI resolves the explicit
process file through its vendor bundle. The vendor loader uses the canonical
`name` from `Config.cpp` as the entry’s identity. For an include-only template,
that identity is the name the consuming process uses to find the template’s
settings. See `OrcaSlicer/src/OrcaSlicer.cpp:2138–2157`,
`OrcaSlicer/src/libslic3r/Config.cpp:948–951`, and
`OrcaSlicer/src/libslic3r/PresetBundle.cpp:614–643,7829–7839,7844–7855,7966–7967,8434–8449`.

The Ares boundary is the manifest subfile decoder in
`crates/ares-core/src/profiles/catalog/document.rs:248`.
`LoadedPresetSources::add_vendor_manifest` calls that decoder before catalog
resolution. The exact lowercase `name` field currently binds the vendor
entry’s identity. Bind a single ASCII-case spelling of `name` to that same
field and interpret its value with the existing string parser. See
`crates/ares-core/src/profiles/catalog/source_records.rs:198–210` and
`crates/ares-core/src/profiles/catalog/document.rs:65`.

This slice covers vendor documents with exactly one spelling of `name`.

## Verification

Slice the same cube in both public CLIs with a manifest-backed Creality
Ender-3 0.4 mm machine, process, and filament. Give the process leaf a
lowercase `include` that refers to an earlier template with
`instantiation=false` and `layer_height=0.21`. Remove the leaf’s own
`layer_height`. Use a manifest-row name distinct from the template’s in-file
name so the include exercises the document identity.

Run Native first in the official and seeded lanes. Vary only the template’s
key spelling between `NaMe` and lowercase `name`. Native returns 0 for both
spellings and emits G-code with a 0.21 mm layer height and `result.json`.
On base `92ae90c055f43dec9fba5d0da64509db2ee073d7`, Ares exits 1 on the
`NaMe` witness before producing either artifact. The lowercase control
returns 0 and matches Native on both artifacts in both lanes.

After the fix, both spellings must return 0 and match Native in both lanes.
Compare the whole G-code after removing only the generator banner and compare
`result.json` with the existing timing normalization. Run the existing vendor
`include`, `inherits`, and `instantiation` key spelling cases in both lanes.
