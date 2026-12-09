# Vendor index list and entry key case

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) reads a vendor index into a nlohmann JSON object in `PresetBundle.cpp:8232–8236`. Exact decoded duplicates collapse before dispatch, with the last value retained. The `boost::iequals` dispatch (`:8262–8277`) appends each matching array to the corresponding list. Apply the same rule to `machine_model_list`, `process_list`, `filament_list`, and `machine_list`. Distinct spellings of a list key are not duplicates: traverse them in the parsed object's bytewise key order and preserve row order within each array. The order of members in the source text does not determine the append order.

The shared `get_name_and_subpath` reader (`:8197–8217`) matches string `name` and `sub_path` fields case-insensitively within each row. If several spellings supply strings, the last spelling in parsed object order supplies the field. This is assignment to one field, not concatenation of values. Apply the row rule to all four lists, including the model `name` used as a model ID.

Port these rules at the raw `VendorManifest` decode boundary in `crates/ares-core/src/profiles/catalog/document.rs`, before `VendorIndex` validation. Reuse `last_wins_object` and share list and row dispatch between required and optional manifests; the optional loader still identifies vendor files by an exact string `name`. Leave root scalar decoding and exact-repeat handling separate from list dispatch. Keep the typed validation of missing or malformed required fields, UTF-8 BOM support, and the catalog transport envelope and vendor child rules unchanged. Native logging and recovery for invalid rows, scalar spelling, and model or preset admission are outside this slice.

## Verification

Reuse the manifest-backed Ender-3 fixture. Compare exit status, complete G-code after the existing banner normalization, and complete `result.json` with only the existing wall-clock fields normalized. Run pinned Native before Ares in the official and seeded lanes.

- A mixed-case process list, a template placed in a mixed-case list alongside the lowercase list, and a mixed-case template `sub_path` must all match the same lowercase 0.21 mm control. Put the template's list after the lowercase list in the JSON text so the split case checks parsed object order rather than source order.
- A row with a lowercase path to the 0.22 mm template and a mixed-case path to the 0.21 mm template must match the lowercase 0.22 mm control. Put the mixed-case spelling last in the JSON text.
- Keep both lowercase controls and the exact-duplicate list and row tests passing.
