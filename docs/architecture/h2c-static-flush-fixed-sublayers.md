# Group resolved fixed sublayers in static Auto For Flush

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`GCode/ToolOrdering.cpp:443–450` resolves mixes before grouping. The first
layer resolves to one whole component (`:2543–2546,2704–2737`); later fixed
sublayers add their physical tools to the layer list (`:2586–2615,2674–2703`).
Grouping takes the resolved lists (`:2903–2908`), expands restrictions from
logical slots to their declared components (`:2910–2923`), and writes the
result back through the existing static map merge (`:3062–3090`).

In Ares `159f5e7cb1`, `filament_group/context.rs` still refuses mixes that
resolved with `enable_mixed_color_sublayer` enabled. Admit resolved fixed
sublayers in static Auto For Flush by layer. Use `LayerTools::extruders` for
the solver; `mixed_resolution` and `mixed_sublayers` retain logical IDs to
identify which slots resolved, not additional solver tools. A flagged slot
that remains in the layer tool list is unresolved and keeps the existing
error. When sublayers are enabled, retain the refusal for active gradients
(including a whole component chosen on the first or last layer); unused
gradient definitions do not introduce grouping tools. Leave the mix
scheduler, restriction expansion, and map publication unchanged. Other
modes, by-object printing, and tower-on parity are outside this slice.

## Witnesses

Use the tower-off `r2-isolated` H2C 0.6 active, unused, and no-mix inputs,
crossing them with the option off and on. Save the checkbox state through
H2C Prepare → Process → Global → Quality → Layer height, then use only
that setting delta on the isolated archives. The tower-off and change-macro
isolation avoids the missing separately tracked retraction work and the stock Type1 return
UB documented in `2026-10-30-tower-return-travel-uninitialized-read.md`.
Do not add a parity fixture for the stock save.

Run live Native `--slice 0` first in Official and Seeded. The isolated active
case preserves head/nozzle/volume maps `2,1,1` / `1,0,1` / `0,0,0`, emits
64 half-height records, and consumes only physical slots 1 and 2. The off
and inactive controls use no half-height records. Compare the complete ordered
Native/API/CLI output with the established generator/vendor timestamp
normalization and raw API/CLI equality. No Native G-code is committed.
