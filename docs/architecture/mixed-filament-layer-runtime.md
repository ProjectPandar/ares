# Mixed filament layer ordering and emission

Upstream is OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. Source paths below are relative to `src/libslic3r`.

## Whole-layer fixed mixes

- `FilamentMixer.cpp:172–197,404–440` and `GCode/ToolOrdering.cpp:2237–2312` define the projection from logical mixed slot to ordered physical components and weights. Read the existing mixed-filament metadata at the ordering boundary. Check physical component references, use equal weights for an incomplete ratio vector, and normalize weights. When sublayers are disabled, snap to the closest fractions with denominators up to ten and normalize again. Preserve component input order for deficit ties.
- `GCode/ToolOrdering.cpp:2482–2509,2704–2744` resolves each participating slot in ascending layer order. Use the slot's previous layer Z and the preceding Z relevant to its owning objects to determine effective height. Add each weight times the integer height in millionths of a millimeter to its deficit, choose the greatest deficit, and subtract the height from the selected deficit. Store the logical-to-physical result on the layer and sort and deduplicate the physical tool list. `:443–500` places resolution before reordering and partitioning.
- `GCode/ToolOrdering.cpp:2902–2927,3062–3106` and `Print.cpp:4661–4682` publish the existing static single-head maps using the resolved physical tool list. Update settings through `options/project_variants/filament_maps.rs` before export.
- `GCode/ToolOrdering.cpp:120–177` and `GCode.cpp:7178–7192,7273–7286` apply the layer mapping to the resolved role's filament as geometry is bucketed. Use the physical list for startup and tool changes, preserving the nominal geometry height for unsplit layers.

The Rust destinations are `project_slice/gcode_emit/tool_ordering` between zero-based conversion and tool reordering, and `project_slice/gcode_emit/layers/tool_buckets` for the role lookup. The current logical-only tool list acts as the input to the `ToolOrdering::resolve_mixed_filaments` port. `LayerTools` owns its resolution through emission. The existing CLI metadata cardinality and config serializers supply the logical inputs. Physical-only jobs continue through the same collection and emission boundaries.

The synthetic X1 Carbon CLI witnesses cover a fixed 50/50 mix with sublayers disabled, and an object using one physical filament with two unused configured slots. Check physical tool selections and compare the complete normalized G-code stream against official and seeded Native.

## Linear two-component gradient on one object

- `GCode/ToolOrdering.cpp:2314–2399,2482–2579,2600–2737` reads the range in single precision and evaluates the linear gradient in double precision. Use the start ratio in the unsplit first-layer deficit selection. Exclude that layer from the run and sample subsequent layers at `(2i + 1) / (2N)` for the zero-based layer index `i` in an `N`-layer run. Multiply the two complementary fractions by the effective height. Apply the terminal whole-layer selection when the lower physical ID would otherwise print below the higher ID despite being dominant. Keep each height paired with its component as IDs are sorted.
- `GCode/ToolOrdering.cpp:2750–2828` enforces ascending component order after tool reordering. Store the split group on the existing layer record. `GCode.cpp:7178–7192,7273–7286` keeps split geometry under the logical slot in the object buckets while the physical component IDs drive the schedule.
- `GCode.cpp:7817–7847,8024–8050,8120–8129` emits the logical bucket once per scheduled component at `print_z - effective_height + cumulative_component_height`. Set the component's layer height and flow fraction before emitting geometry, preserve lazy Z motion and object end labels, and restore nominal layer state. `GCode.cpp:9517–9523` multiplies extrusion volume per distance by that fraction and reports the component height.

The Rust destinations are `project_slice/gcode_emit/tool_ordering` for the split plan and order constraints, `project_slice/gcode_emit/layers` for component emission, and the existing extrusion path writer for effective height and flow. The nominal layer and role buckets supply the geometry to the component emitter. If the gradient needs more than approximately 400 lines of new code, split the port at `LayerTools` into linear scheduling and order constraints, then logical bucket retention and physical component extrusion. The CLI gradient fixture proves first-layer behavior, physical selection, reversed sublayer proportions near the two ends, and complete normalized G-code equality in both Native lanes.

## Deferred upstream boundaries

- Custom curves, per-part identity, multiple-object gradient run gaps, and gradient painting and support interactions (`ToolOrdering.cpp:2399–2481,2600–2671` and `GCode.cpp:7878–8023`). General fixed-mix sublayer scheduling follows its own split-height path (`ToolOrdering.cpp:2580–2598`).
- Mixed-slot tower admission and the Type1 plan for the resolved schedule (`PrintConfig.cpp:10481–10504` and `Print.cpp:5189–5207,5365–5431`). Type2 and automatic multi-head assignment require their own ports.
- Direction-dependent flush volumes and incoming physical-filament temperatures (`GCode.cpp:11119–11208,11280–11341` and `Print.cpp:5382–5431`). Strict payload diagnostics belong to `FilamentMixer.cpp:800–907` and `PrintConfig.cpp:12667–12679`.

All witnesses use the public saved-project CLI path with synthetic 3MF fixtures. Run the official and seeded comparisons on clean committed trees, and check output equality across core counts.
