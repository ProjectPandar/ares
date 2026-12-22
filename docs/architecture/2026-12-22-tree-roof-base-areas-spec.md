# Tree support roof base areas

## Rewrite boundary

Authority: OrcaSlicer v2.5.0 (`40ecc66f7`).

| Upstream | Behavior | Rust destination |
| --- | --- | --- |
| `Support/TreeSupport.cpp:2171-2175` | `top_base_interface_layers = min(num_top_base_interface_layers, top_interface_layers > 0 ? top_interface_layers - 1 : 0)` | `non_organic/drawing.rs` helper from `InterfaceCounts::{top, top_base}` |
| `TreeSupport.cpp:2329-2343` | nodes with `obj_layer_nr > 0`, `support_roof_layers_below > 1`, `!is_sharp_tail` go to `roof_base_areas` when `support_roof_layers_below <= top_base_interface_layers`, else `roof_areas` | `non_organic/drawing/areas.rs` `LayerAreas::{roof, roof_base}` and `NodeDrawing::run` |
| `TreeSupport.cpp:2359-2366` | close `roof_areas` and `roof_base_areas` separately, intersect with machine border, subtract roof from roof base, record `first_base_roof_area = roof_areas.size()`, append base to roof | `non_organic/drawing.rs::close_roofs` |
| `TreeSupport.cpp:2368-2375` | subtract combined roof areas from `roof_1st_layer` and from base areas, intersect both with machine border | same |
| `TreeSupport.cpp:2571-2585` | roof groups use `interface_as_base = roof_idx >= first_base_roof_area`; roof-first groups use `top_base_interface_layers > 0`; floor groups keep `floor_interface_as_base` | `non_organic/drawing/groups.rs::build_groups` |
| `TreeSupport.cpp:2626-2641` | interface ids sequence over printed roof and roof-first layers; does not overwrite `interface_as_base` | `groups.rs::{sequence_interfaces, assign_interface}` |

## Included

Non-organic tree support (Slim, Strong, Hybrid): per-node roof/roof-base routing, separate closing and subtraction, `first_base_roof_area`-driven `interface_as_base`, roof-first `interface_as_base`, and interlaced interface id assignment to roof-first groups. Organic tree support, SupportMaterial, and branch geometry are unchanged.

## Deferred

None in this slice. The remaining deferred items of
`2026-11-09-tree-roof-layer-counter-spec.md` (interlaced quarter-turn roof
angle and const-overload reversal isolation) are separate behaviors with their
own witnesses.

## Witness

Public Native-backed test in `orca_parity/runner/tree_support/roof_layers.rs`:
Tree Slim on a two-cantilever overhang whose undersides sit one layer apart
(`tree-roof-base.stl`), with a soluble interface filament, zero top contact
distance, and four top interface layers. This gives `top_base = 2` and a layer
containing both roof (count 3) and roof-base (count 2) nodes. The test asserts
the Native reference mixes `Support` and `Support interface` roles in one layer
and compares the complete Ares output against Native.
