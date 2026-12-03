# Per-part linear gradients with the Type1 prime tower

Port the interaction between per-volume mixed gradients and Type1 tower planning in OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), on Ares `bd51209f2bbf26e57298b2cb6ee5466ff17c8f9f`. This slice covers by-layer printing on the stock X1 Carbon 0.4 mm profile with two distinct physical components, a linear gradient, and disjoint model parts in one object. `GCode/WipeTowerEstimate.cpp:62–73` selects the stock Bambu Lab Type1 path.

## Region admission and resolved order

`PrintApply.cpp:1092–1169,2062–2079` tags eligible model-part regions from the mixed-slot and gradient settings; it has no tower exclusion. Remove the temporary `!print.enable_prime_tower.0` exclusion in `crates/ares-core/src/project/region_graph/gradient.rs::supports_per_part` for the Type1 route. That gate currently suppresses both region tagging in `project/effective_config/candidates.rs` and slot admission in `project_slice/gcode_emit/tool_ordering/mixed.rs::MixedFilaments::from_config`. Preserve the existing by-layer restriction, two-component eligibility, region interning and stable volume identities.

`GCode/ToolOrdering.cpp:910–943,2461–2481,2600–2671` collects and segments tagged-volume layers, then attaches the per-volume run metadata to the mixed group. Reuse `MixedFilaments::record_volumes`, `tool_ordering/mixed/volumes.rs::VolumeRuns` and `MixedSublayerGroup` for that behavior. `ToolOrdering.cpp:442–473,2674–2703` resolves the physical tool order before filling tower partitions. Preserve whole-layer selection on layer zero, component ordering, and the existing volume-local terminal collapse. The tower planner consumes the resulting layer tool list, not the list of individual volume passes.

## Tower planning and emission

`Print.cpp:5339–5431` plans Type1 changes for the resolved physical tools at each `LayerTools::print_z` and `wipe_tower_layer_height`. Wire the per-volume schedule through the existing `project_slice/gcode_emit/tool_ordering.rs` partitioning and `wipe_tower/type1/planning.rs::prepare` path. Tower passes use the nominal tower layer height and existing prime/purge semantics; model volume heights do not enter tower planning or create extra tool changes. Do not create a separate planner for mixed filaments.

`GCode.cpp:7466–7539` emits the planned tower transitions in the physical-tool pass. `GCode.cpp:7817–7847,7850–7853,7945–8022` emits the model at the sampled volume height and cumulative Z, using the region tag to filter the geometry. Reuse the existing `layers/tool_buckets.rs::append_sublayers`, stored-island traversal and `layers/tool_entry.rs` emitter. Preserve ordinary object labeling, tower support and order. Defer Type2, by-object, custom curves, paint, support and changes to configuration validation or purge algorithms.

## CLI parity

Use one stock X1 Carbon saved object with disjoint 3 mm and 6 mm parts on the same 0.20 mm grid, mixed slot 3 with components `1,2`, and range `0.85,0.15`. Cross slot 3's per-part flag with `enable_prime_tower`. Reuse the existing tower-off `parts-gradient.3mf` and `parts-control.3mf` cases. At nominal Z 0.40 mm, Native prints the two parts at 0.165/0.167586 mm on T0 and 0.035/0.0324138 mm on T1, with actual 0.20 mm tower passes. With per-part off, both parts use 0.167586/0.0324138 mm. Before the fix, only the per-part tower-on case differs: Ares prints 0.20 mm walls on the unresolved logical slot and omits the tower.

Compare complete ordered G-code in official and seeded Native, normalizing only generator metadata. On the fixed tip, require both tower-on witnesses, the tower-off controls, paired broad parity, raw one-/four-core equality and base/tip byte identity for the controls.

## Type2 addendum

This extends the tower-enabled slice to the stock Creality Ender-3 0.4 mm Type2 route, superseding the Type2 deferral and Type1-only admission above. `Print.hpp:1345–1347` selects the tower implementation independently of region eligibility. `PrintApply.cpp:1092–1169,2062–2079` has no tower condition. Remove the tower exclusion from `supports_per_part` entirely; retain the by-layer and sublayer checks. Do not add a tower-kind or printer-family check to region tagging or mixed-slot admission.

`Print.cpp:5499–5565` plans Type2 transitions from the same resolved `LayerTools::extruders`, `print_z`, and `wipe_tower_layer_height`, with its own priming and purge rules. In Ares, `wipe_tower/planning.rs::prepare` already consumes these inputs and the common mixed-sublayer emitter applies per-volume heights to the model. Reuse both paths without changing tower dispatch, priming, or purge calculations. Other Type2 profiles and the other deferred interactions are outside this witness.

Add an Ender-3 fixture with the same two disjoint parts, two distinct PLA components and linear gradient, a saved Type2 tower at a printable interior position, and per-part sublayers enabled. Native uses physical filaments `2,1` and emits real nominal-height Type2 tower passes along with distinct model heights for the two parts. Before the fix, Ares retains logical filament `3` and emits no tower. Compare the complete generator-normalized ordered G-code in both Native lanes. Before removing the exclusion, both per-part tower-on witnesses must fail while the three existing controls pass.
