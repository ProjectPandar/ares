# Hybrid support routing on belts

Reference: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). Paths below are relative to `src/libslic3r/`.

`Support/TreeSupport.cpp:1901–1955` dispatches Hybrid through the non-Organic tree generator. The model-contact descent uses `support_on_build_plate_only` (`:2408–2524,2980–3029`), not a particular belt angle. The same style consumes projected support paint: subtract blockers (`:1174–1178,1254–1260`), then append contacts from enforcers (`:1275–1282`).

For automatic Hybrid, keep the existing model-rest placement and material eligibility without the X/+30° requirement. For eligible Hybrid facet paint, select the Hybrid paint route by support type and style, then apply the existing material, placement-frame, axis, enforced-layer, state, and brim checks. Keep general belt geometry validation and the configured plate-only routing. Do not change the generator, paint projection, or the separate paint angle restriction for other styles.

Use `tests/parity/belt-tree-support/slim-shelf.3mf` at X/+45° and X/+35° for bare Hybrid model rest, mixed-painted Hybrid model rest, and mixed-painted Hybrid plate-only. Native support extrusion must differ between model-rest and plate-only cases, and mixed paint must change the plate-only extrusion relative to the bare control. In Official and Seeded, compare the complete ordered Native, CLI, and public Rust API G-code after removing only the generator banner.
