# Loaded mixed-component reference validation

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) checks references in `src/libslic3r/FilamentMixer.cpp:852–874` after parsing the complete component list. It visits mixed slots in order and checks each component in its declared order:

1. Reject an ID above the number of physical (unflagged) slots.
2. Otherwise, if the ID equals the current one-based slot, report `slot N: cannot reference itself as a component`.
3. Otherwise, if the ID identifies any mixed slot, report `slot N: component C references a mixed filament slot`.

Stop examining that slot's components at the first error, then continue to the next mixed slot. Keep `; ` joining for diagnostics under `filament_mixed_components` (`:748–757`). The same slot may satisfy both reference predicates; self-reference takes priority. A range error on an earlier component is not overwritten by a later self-reference.

Extend `crates/ares-core/src/options/validation/loaded/mixed_components.rs` within the existing complete-vector and well-formed decimal list boundary. Keep first-key precedence in the loaded-config map (`PrintConfig.cpp:12664–12680`), existing CLI `-18` mapping (`OrcaSlicer.cpp:4277–4283`), and the current limits on syntax, ratios, gradient handling, and mixture admission. This does not change runtime component selection.

Cartesian CLI witnesses use `[0,1,0]`, slot 2 `1,2` for self-reference, and `[0,1,0,0,1]`, slot 2 `1,3`, slot 5 `1,2` for mixed-slot reference. The precedence case uses `[0,1,0]`, slot 2 `3,2`; only the range error for component 3 is reported. Each compares exact stderr, Linux process status 238, result code `-18` and error text, and absence of G-code. Keep the existing valid and physical mixed-filament controls.
