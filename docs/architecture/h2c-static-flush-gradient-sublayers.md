# Group resolved gradient sublayers in static Auto For Flush

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
resolves mixes before grouping (`GCode/ToolOrdering.cpp:443–450`).
For a two-component gradient, the resolver computes the height split
from the position within the run (`:2316–2355,2547–2573`). A resolved
layer may use both components or a whole component (`:2674–2737`).
Grouping reads the post-resolution physical tools (`:2903–2908`),
not the mix type. Logical slot IDs still identify which restrictions to
expand to their declared components (`:2910–2923`).

Remove the gradient-only refusal from static Auto For Flush by layer.
Reuse the fixed-sublayer solver inputs, limit expansion, and map merge.
If a flagged logical slot remains in the layer's tool list, keep the
unresolved refusal. Retain the tower-on sublayer refusal and leave other
modes, by-object printing, and the gradient scheduler unchanged.

## Witnesses

In H2C 0.6 Prepare, edit the active two-PLA mixed slot and enable the
default `1 → 2` Gradient Effect. Keep Mixed color sublayer enabled and
disable Prime tower. The save has a `0.9000,0.1000` range, empty custom
curve, and per-part mode off. On the existing tower-off slice 3 archive,
apply the same gradient flag and range and compare sublayers on/off.

Run live Native `--slice 0` first in Official and Seeded for the exact
unsliced GUI save and the isolated pair, then replay the same inputs in
Ares. The active-on Native result emits 64 variable-height split records,
retains head/nozzle/volume maps `2,1,1` / `1,0,1` / `0,0,0`, and uses only
the physical slots. The off case emits no splits. Verify complete ordered
Native/API/CLI equality and raw API/CLI equality on the isolated pair.
Use only the established timestamp normalization. The exact GUI save
retains the stock change macro; track any independent retraction macro failure
separately, without changing the template or bypassing errors in Ares.
No tower-on output or custom/per-part gradient parity is qualified here.
