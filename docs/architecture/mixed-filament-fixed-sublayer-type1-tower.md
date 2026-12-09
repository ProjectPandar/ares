# Fixed-ratio mixed sublayers with a Type1 prime tower

Port fixed-slot admission for the stock Type1 prime tower from OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` on Ares `e31e49ef563f7b48b5eb852b32466c5cca5f4a59`. The witness covers a single cube on the stock X1 Carbon 0.4 mm profile with by-layer printing, one fixed slot, two distinct physical components, and finite positive ratios. `WipeTowerEstimate.cpp` lines 62–73 select Type1 for Bambu Lab printers.

**Deferred scope.** Type2 towers and all tower variants outside the stock Type1 path are deferred. Gradient slots with more than two components are also deferred. `FilamentMixer.cpp` lines 882–886 require exactly two components when the gradient flag is set.

## Admission, scheduling, and emission

`GCode/ToolOrdering.cpp` lines 2542–2551 and 2586–2615 compute fixed sublayer heights above the first layer regardless of `enable_prime_tower`. Lines 2674–2703 pair sorted physical components with their heights and add the tools to the layer schedule. `ToolOrdering::sort_and_build_data` at lines 442–473 resolves and orders the tools before filling tower partitions and preserves the component order after tower-tool insertion. `fill_wipe_tower_partitions` at lines 1046–1064 counts changes in the resulting physical schedule.

Remove the `!print.enable_prime_tower.0` exclusion from the fixed-slot admission in `MixedFilaments::from_config` in `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/mixed.rs`. Reuse the existing fixed-component schedule and the Type1 planner it feeds through `tool_ordering.rs`. Keep the tower tool change and model sublayer in the same physical-tool pass. `GCode.cpp` lines 7466–7539 run the tower change for the scheduled tool, and lines 7817–7847 emit the model sublayer at its cumulative Z. Layer zero uses whole-layer selection, and tower extrusion uses the nominal layer height.

## CLI parity

Cross the two values of `enable_mixed_color_sublayer` with the two values of `enable_prime_tower` on the same 0.20 mm layer grid. The fixed slot lists components `2,1` with ratios `0.73,0.27`. At nominal Z 0.40 mm the split-and-tower witness has 0.20 mm tower passes and model walls at 0.054 mm on T0 and 0.146 mm on T1. The whole-layer tower control verifies tower emission with splitting disabled. The existing tower-disabled fixtures cover the same geometry in both split modes.

Compare complete ordered G-code in both Native lanes with generator metadata normalized. Before the fix, the split-and-tower witness differs at byte 74 and the other three matrix entries pass.
