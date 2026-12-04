# Fixed mixed filaments in by-object printing

Port the per-object mixed-filament resolution of OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` on Ares `e7140aa90f3a46fb04b8601a3fca1deaccc6fdaf`. The slice covers a towerless X1 Carbon plate with one object and one fixed two-component mixed slot. The object uses both physical components for ordinary extrusion roles as well.

## Upstream boundary

- `GCode.cpp` lines 3622–3649 construct and sort a per-object `ToolOrdering` for startup. Lines 4640–4663 select or rebuild that ordering for emission, and lines 4715–4716 pass it to `process_layers`.
- `GCode/ToolOrdering.cpp` lines 506–550 collect a single object's layers and extruders. `sort_and_build_data` at lines 479–499 resolves mixed slots before reordering for flush volume and enforcing component order. `resolve_mixed_filaments` at lines 2542–2551 through 2746 emits fixed sublayers after the first layer when enabled and uses whole-layer selection otherwise.
- `GCode.cpp` lines 7817–7849 emit each mixed group in the corresponding physical tool's pass. Sequential printing reaches the same per-layer emitter.

## Rust boundary

Extend `project_slice/gcode_emit/tool_ordering/mixed.rs::MixedFilaments::from_config` to admit the fixed slot on the by-object path. Reuse `tool_ordering.rs::collect_layers` for the object's layer grid and `finish_layers` for physical tool ordering and statistics. `layers.rs` already builds `OrderingScope::Object` and drives the layer emitter with that result. Feed its physical schedule to startup and model emission through the existing ordering consumers. The by-layer-only admission is the temporary boundary being replaced. The first layer uses whole-layer selection in both modes.

The witness registers both physical tools through the top and bottom surface roles. Native's sequential path initializes the writer from `Print::extruders` at `GCode.cpp` line 3648. `Print.cpp` lines 689–701 and 773–781 and `PrintRegion.cpp` lines 79–100 collect those role assignments. `GCodeWriter.cpp` lines 803–810 and 1667–1675 require an exact match for the selected filament in the installed inventory. For the all-mixed cube, `GCode.cpp` line 3648 installs the logical slot without its physical components. Selecting an unregistered component violates the exact-match assertion in `GCodeWriter::toolchange` at `GCodeWriter.cpp` lines 806–807. With assertions disabled, an ID greater than every installed ID makes the lookup return `end()`, which the next line dereferences, causing undefined behavior. The slice excludes this assertion failure and undefined behavior path. Multiple objects and copies, gradients, paint, support, and towers are deferred.

## CLI witnesses

Use the same synthetic cube on logical slot 3 with components `2,1` and ratios `0.73,0.27`. Its top surface uses physical filament 1 and its bottom surface uses physical filament 2. Cross `print_sequence` with `enable_mixed_color_sublayer` for four cases. Compare the complete ordered CLI G-code with only generator metadata normalized in both Native lanes.

With splitting enabled, Native starts on T1 and prints the Z 0.40 mm outer walls at 0.054 mm on T0 and 0.146 mm on T1. Before the fix, Ares starts on logical slot 3 and prints one 0.20 mm wall in by-object mode. Split-off by-object is a positive whole-layer control. Both by-layer cases retain parity.
