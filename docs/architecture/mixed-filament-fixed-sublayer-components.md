# Fixed-ratio sublayers with three physical components

Port the fixed-slot component sequence from OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` on Ares `671565f4132f7167ef56be5a2ebe191756950d10`. The new witness covers one synthetic object on the stock X1 Carbon 0.4 mm profile with by-layer printing, one fixed slot, three distinct physical components, finite positive decimal ratios, and the tower disabled. Gradients with more than two components, tower interactions, and mixed-filament validation are deferred.

## Component schedule and emission

`src/libslic3r/GCode/ToolOrdering.cpp` lines 2284–2311 load the component list and ratios and apply ratio snapping in whole-layer mode. Lines 2542–2551 and 2586–2615 compute the effective slot height, then multiply it by each fixed ratio to build a group. Lines 2674–2737 sort the component and height pairs together by physical tool ID, add every component to the layer schedule, and select a whole-layer tool via height-weighted deficit round-robin on layer zero or when splitting is disabled. Lines 2750–2828 enforce the sorted component sequence using adjacent constraints and keep the flush optimizer's priority among ready tools.

In `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/mixed.rs`, replace the fixed two-component admission and pair representation with the upstream N-component vector in `MixedSublayerGroup`. Keep the existing two-component rule for gradients and their object and volume overrides. Reuse the existing effective slot-height and ratio logic for fixed groups, retain authored ratio-to-component pairing when sorting, and schedule every group member. Generalize `enforce_component_order` to account for adjacent members of each group while preserving the ready-tool priority.

`src/libslic3r/GCode.cpp` lines 7817–7847 select the current tool's component and derive its Z by adding the cumulative heights through that component to the slot's base Z. Reuse `layers/tool_buckets.rs::append_sublayers` and the existing instance emitter for each component, retaining the logical-slot bucket until its final component consumes it. The final mixed entry in the physical tool's tour continues to own the label flush.

## CLI parity

Use the same cube with 0.20 mm layers for both modes. Logical slot 4 lists components `3,1,2` with ratios `0.51,0.19,0.30`. Layer zero prints whole with physical filament 3. At nominal Z 0.40 mm, the split witness deposits walls on T0, T1, and T2 in order at heights 0.038, 0.060, and 0.102 mm. The control disables `enable_mixed_color_sublayer` and exercises all three physical components on whole layers.

Commit the split witness and control before implementation. In both Native lanes, require the split witness to reproduce the ordered stream difference at byte 74 and the control to pass. Compare complete ordered G-code with only generator metadata normalized.
