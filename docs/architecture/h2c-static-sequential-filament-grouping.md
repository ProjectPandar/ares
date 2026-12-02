# Static filament grouping for sequential H2C prints

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
collects the layers of each print instance in model order in
`src/libslic3r/Print.cpp:3670–3696`. Each instance contributes its own
layer filament sequence. `Print.cpp:3698–3743` recommends one static
nozzle grouping for the plate and writes the used filaments' automatic
mappings back to the configuration. The per-object ordering then reads
those assignments (`Print.cpp:3779–3783`,
`GCode/ToolOrdering.cpp:3019–3024,3062–3064`).

In `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/recommend.rs`,
collect and concatenate the per-instance layers for static sequential
Auto For Flush. Use the existing geometric and filament restrictions
and publish the result before planning the individual objects. The
existing merged-layer ordering is the temporary input for by-layer
jobs and continues to serve that path. Replace the sequential rejection
in `tool_ordering/filament_group/mod.rs` for this scope and use the
existing static small-enumeration solver and map refresh.

This slice covers supported static H2C Auto For Flush assignments.
Dynamic grouping, sequential manual multi-nozzle mapping, mixed slots,
loaded nozzle inventory, and incoming-tool priming are deferred.
The KMedoids search is deferred while its reference contract is open.

Compare complete Native, Core API and CLI G-code in the official and
seeded reference modes for two spaced cubes printed sequentially with a
shared PLA slot. The saved map deliberately routes that slot to a different
head from the automatic result. Repeat the comparison for the same plate
printed by layer. Check that Ares produces identical ordered output with
one or four available CPUs.
