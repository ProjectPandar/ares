# Fixed-ratio sublayers across object layer grids

Complete the object-count portion of the OrcaSlicer v2.5.0 `ToolOrdering::resolve_mixed_filaments` port on `8d14eec8e31e60202061d7dbf39c231b126f046f`. Remove the temporary two-object admission limit from `MixedFilaments::from_config` in `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/mixed.rs`. The covered saved project is towerless and by-layer with one shared fixed-ratio slot, two distinct physical tools, and valid positive decimal ratios.

## Upstream ownership

At Native pin `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`, `src/libslic3r/GCode/ToolOrdering.cpp` lines 825–830 and 897–908 record object layer indices and mixed-slot membership. Lines 2357–2368 take the union of the grids of every owning object. Lines 2484–2509 and 2739–2746 derive the effective slot height from the previous slot appearance and relevant object layers. The union and height calculation apply to any number of objects.

The fixed branch multiplies that height by the unsnapped ratios at lines 2542–2555 and 2586–2612, sorts the paired heights and tools at 2674–2701, and uses whole-layer deficit round-robin on the first layer at 2702–2725. In Rust, reuse `MixedFilaments::record_object`, `Slot::prepare_runs`, and `MixedFilaments::resolve_layer` for that shared height. `MixedSublayerGroup` and the existing emitter consume the sorted pair. The object-count guard is the scaffold being removed. Separate parity slices cover multiple fixed slots, gaps involving a physical-only object, gradients, validation, and towers.

## Mixed-slot instance order

In the island-level branch of `src/libslic3r/GCode.cpp` at lines 7317–7330, OrcaSlicer builds `filament_plan.first` in layer object order, then in instance index order. The mixed-sublayer loop at line 7849 consumes that vector. Ares `layers/island_visits.rs::InstanceTour::append_sublayer` must restore `(object_index, copy)` order for that branch before appending each component's mixed-slot entries. The existing four-object witness exercises this at nominal Z 0.68 mm on T0, where Object 2 must precede Object 3. The strict stream comparison includes the resulting travel moves, estimates, and `M73` commands.

## CLI proof

Use the synthetic three-object grids at 0.20, 0.16, and 0.12 mm and add a 0.14 mm grid for the four-object case. All use logical slot 3 with components `2,1` and ratios `0.73,0.27`. Both split witnesses should exercise positive walls on T0 followed by T1 at Z 0.36. The three-object pair is 0.0108 and 0.0292 mm. The four-object grid inserts Z 0.34, so the pair at Z 0.36 is 0.0054 and 0.0146 mm. Both Native lanes show these results in probe `1387232`.

Commit the split-on witnesses and their flag-off controls before the production fix. In official and seeded, require the two enabled cases to fail at the unresolved logical slot and require both controls and the existing two-object split to pass. Compare complete ordered streams with only the generator line normalized. After removing the predicate, verify focused parity and a paired broad comparison against `8d14eec8e` by exact test name. Compare raw output across CPU 1 and 4 for each new fixture and compare flag-off raw bytes against the base. Check formatting, workspace all-target Clippy with default and all features, and the core and adapter WASM builds.
