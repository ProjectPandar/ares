# Organic tree support keeps first-layer roof tips

## Upstream behavior

In v2.5.5 `organic_draw_branches` adds build-plate roof tips that have no
parents and no upper node to `slices.front()` before allocation
(`TreeSupport3D.cpp:4266-4290`): for every front-layer element with empty
parents, `to_buildplate`, `supports_roof` and `result_on_layer` set, it
creates a `make_circle_num_segments(radius, 25)` polygon, subtracts the
collision and bed areas, and appends it. `generate_interface_layers` also no
longer skips when `intermediate_layers` is empty
(`SupportCommon.cpp:194-210`), preserving organic precomputed interface layers
when all tips are on the first layer.

## Ares correction

`tree/organic.rs` adds the fixed 25-segment circle helper. `drawing.rs` adds
the first-layer roof tip polygons after tree slices are combined; and
`tree/organic/interfaces.rs` runs interface projection whenever interfaces
are configured, preserving precomputed roofs when there are no base layers.

## Witness

`tests/parity/organic-first-layer-roof-tips/witness.3mf`: a 2 mm plate
overhanging a 10 mm cube by 2 mm at 0.8 mm above the bed, organic support
with 0.2 mm top gap and 2 interface layers. Official 2.5.0 emits one
`;TYPE:Support` occurrence; 2.5.5 emits three, one per support layer.
