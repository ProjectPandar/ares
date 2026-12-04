# Empty fixed-mix ratios with sublayers enabled

Port the empty-ratio case of OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) on Ares `fc2eb433f3fad677cc52dba7c48274877abf69da`.

`FilamentMixer.cpp` lines 694–699 accept a wholly empty `filament_mixed_sublayer_ratios` slot value. `parse_mixed_ratios` at lines 404–430 supplies one weight of `1 / component_count` for each component when it has no parsed weights. `GCode/ToolOrdering.cpp` lines 2299–2311 use those weights and snap them only in whole-layer mode. Lines 2542–2551 and 2586–2612 use the unsnapped weights to compute fixed sublayer heights after the first layer.

In `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/mixed/ratios.rs::parse`, replace the split-fixed path's rejection of the empty string with the upstream equal-weight result. `MixedFilaments::from_config` in `tool_ordering/mixed.rs` should then pass the slot into the existing fixed scheduler. Keep the first layer whole and leave explicit ratios and split-off behavior unchanged. Nonempty token parsing, count mismatches, nonfinite values, loaded diagnostics, and gradient resolution are outside this slice.

The CLI witness is a towerless stock X1 Carbon cube with nominal 0.20 mm layers. Logical slot 3 maps to physical filaments `2,1`. Cross empty and explicit `0.5,0.5` ratios with splitting enabled and disabled. For empty ratios with splitting enabled, Native starts on T1 and emits Z 0.40 outer walls at 0.10 mm on each of T0 and T1. Before the fix, Ares starts on logical slot 3 and emits a single 0.20 mm wall. The other three cases match before the fix. Compare complete ordered G-code in both Native lanes, normalizing only generator metadata.
