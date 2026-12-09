# Plate settings in CLI assembly lists

Upstream: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

`libslic3r/Format/AssembleList.cpp:75–77` loads `plates[].plate_params` as a map from setting names to serialized string values. `OrcaSlicer.cpp:844–855` creates each `PlateData` and deserializes the map in key order into that plate's config. `slic3r/GUI/PartPlate.cpp:8552` applies the saved config to the corresponding `PartPlate`. At slice time, `OrcaSlicer.cpp:6924–6926` takes the composed print config, applies the selected `PartPlate`'s config, and then reapplies explicit extra CLI options.

Keep each assembly-list map with its plate until the selected slice is prepared. Use shared project configuration decoding and overlay semantics: composed settings, then only the current plate's settings, then explicit CLI edits. `wall_loops` is a test witness, not a special case in the decoder. The overlay must reach the selected plate's effective settings and G-code configuration without changing other plates, object/region override ownership, positional assembly, packing, or saved-project plate metadata rules. An absent or empty map makes no change. Do not introduce new arrangement flags, geometry types or print-sequence routing.

## Verification

Slice a 10 × 10 × 1 mm STL with a two-wall process preset. Compare an empty plate map with `plate_params: {"wall_loops":"1"}`. Native must reduce the inner-wall markers from five to zero while retaining five outer-wall markers. Also slice both selections of the same two-plate list with this map on plate 1 only; its selection must emit no inner walls, while plate 2 keeps the process preset's inner walls. Repeat fixed and arranged placements in the official and seeded lanes. Compare exit status, complete output inventory, ordered G-code with only the generator stamp normalized, and the full result report with wall-clock fields normalized.
