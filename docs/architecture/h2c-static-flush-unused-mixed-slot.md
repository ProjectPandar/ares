# Admit unused mixed slots in by-layer Auto For Flush

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`GCode/ToolOrdering.cpp:443–450`, resolves mixed slots before reordering and
static grouping. `:2255–2271` records a mixed slot only when its logical ID
occurs in layer tools, before replacing it with physical components. Adding
an unused slot to the Prepare palette does not introduce a tool into a layer.
`ToolOrdering.cpp:2903–2923,3062–3089` uses actual layer tools for grouping and
merges the applied result back into the project maps; the unused slot remains
in the project palette.

## Scope

In `project_slice/gcode_emit/tool_ordering/filament_group/context.rs`, replace
the blanket mixed-slot refusal for static, by-layer Auto For Flush with a
check of actual layer use. `tool_ordering.rs` resolves mixed layers before
`recommend.rs` invokes the grouping context. The original logical slot
survives resolution in `LayerTools::mixed_resolution` (whole layers) or
`mixed_sublayers` (split layers); unresolved flagged slots still occur in the
layer tool list. Do not infer that a slot is unused from the resolved physical
IDs alone. Retain the existing unsupported-context error for used mixes and
for other modes or print sequences previously refused on mixed-slot grounds.
Leave all other grouping guards and the existing palette/map write-back intact.

Used mixed-slot grouping is a separate slice: `ToolOrdering.cpp:2912–2923`
expands geometric restrictions to mix components, and `Print.cpp:3673–3702`
uses a different expansion for by-object grouping. This slice does not change
restriction expansion, mixing, sequencing, tower generation, Match, or
selector/switcher behavior.

## Witnesses

Use the three `r2-isolated` derivatives of actual unsliced H2C 0.6 GUI saves:
no mixed slot, unused slot 3 (50/50 PLA slots 1 and 2), and the same slot
assigned to cube-1. All use Auto For Flush and Standard counts `1;6`.
The exact GUI saves use stock tower/change G-code that hits the already
tracked `new_extruder_retracted_length` dependency: the separately tracked retraction work
is missing from the assigned base `8509690361`. To isolate grouping, the
derivatives restore only the source input's tower-off setting and its
`change_filament_gcode` across all three archives. No geometry, assignment,
mode, inventory, or mixing edit is added by the isolation. Replay the exact
GUI saves separately once the next integration is available.

Run live Native `--slice 0` first in Official and Seeded. Compare complete
ordered Native/API/CLI G-code for the unused-slot case and no-mix control
with the established timestamp normalization. The control maps heads/nozzles/
volumes to `2,1` / `1,0` / `0,0`; with the unused slot they are `2,1,1` /
`1,0,1` / `0,0,0`, retaining the third palette entry. Native also slices the
used case; Ares must still refuse it with the existing grouping error and
produce no G-code. No Native output is committed.
