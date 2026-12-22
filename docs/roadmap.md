# Ares roadmap

## Future milestone gate
Every future milestone must be a source-cited Rust rewrite slice of `OrcaSlicer/src/libslic3r` or `OrcaSlicer/src/libvgcode`. Specs and plans must name the upstream files/classes/functions being ported, define the Rust crate/module boundary, list included and deferred upstream behavior, and avoid adding Ares-owned pipeline abstractions except as temporary compatibility shells around named upstream concepts. Milestones that add slicing, G-code, configuration, or viewer-data behavior must start from the owning upstream boundary rather than from a new Ares pipeline design. See `docs/architecture/ard-0020-future-milestone-rewrite-gate.md`.

This applies to every later milestone: the default design target is an upstream `libslic3r` or `libvgcode` rewrite slice, not an Ares-authored pipeline. Any milestone that cannot point to the upstream source boundary and the Rust destination boundary must be rejected or rewritten before work begins.

Upstream baseline: OrcaSlicer v2.5.0 (`40ecc66f7`), pinned in `.github/workflows/tier1.yml:24` and recorded in [the v2.5.0 baseline release note](architecture/2026-11-12-upstream-baseline-v2.5.0-release.md).

## Completed

Each line names a closed source-bounded slice, its Ares destination module (with the upstream owner it ports), and the CI-run parity test that proves it. Per-slice history, witness artifacts, and the superseded M1-M852 / 22O task logs live in git history and the linked architecture records.

### Slicing entry, configuration, and shared plumbing
- **Option-only STL lifecycle** - `crates/ares-core/src/project_slice/option_stl.rs`, `crates/ares-core/src/slicer_context.rs` (`OrcaSlicer.cpp:4248-4259`, `Model.cpp:1896-1926`) -> `crates/ares-cli/tests/orca_parity/option_only_stl.rs`.
- **v2.5.0 final baseline** - `.github/workflows/tier1.yml:24` pins `40ecc66f7`; supersedes the v2.5.0-beta migration plan; baseline pin, no runtime assertion.
- **Unknown-key CONFIG_BLOCK echo** - `crates/ares-core/src/options/config_export/full_config.rs` (`Config.cpp:608-629`, `GCode.cpp:5591-5646`) -> `crates/ares-cli/tests/orca_parity/unknown_key_config_block.rs`.
- **Project settings boolean wire forms** - `crates/ares-core/src/project/raw_settings.rs` (`Config.cpp:905-990`, `Config.hpp:1828-1848`) -> `crates/ares-cli/tests/orca_parity/runner/project_settings_bool_wire.rs`.
- **Profile-based slicing entry** - `crates/ares-core/src/profiles/full_fff_config.rs`, `crates/ares-core/src/profiles/compatible/`, `crates/ares-wasm/src/profiles.rs` (`PresetBundle::full_fff_config`) -> `crates/ares-cli/tests/orca_parity/load_settings_cli.rs`.
- **3MF vertex coordinate defaults** - `crates/ares-core/src/project/model_xml.rs` (`Format/bbs_3mf.cpp:3772-3782`, `5485-5495`) -> `crates/ares-cli/tests/orca_parity/runner/resource_vertex_defaults.rs`.
- **Shared triangle vertex-index defaults** - `crates/ares-core/src/project/model_xml.rs` (`Format/bbs_3mf.cpp:3813-3819`, `5526-5532`, `508-514`) -> `crates/ares-cli/tests/orca_parity/runner/resource_triangle_defaults.rs`.
- **Modifier feature filament IDs** - `crates/ares-core/src/project/effective_config/candidates.rs` (`PrintObject.cpp:3592-3705`, `PrintApply.cpp:1032-1055`, `PrintRegion.cpp:13-15,81-86`) -> `crates/ares-cli/tests/orca_parity/runner/modifier_feature_filament.rs`.
- **Resource build/item non-consumption** - `crates/ares-core/src/project/load/graph.rs`, `crates/ares-core/src/project/model_xml.rs` (`Format/bbs_3mf.cpp:5612-5687`, `3893-3909`) -> `crates/ares-cli/tests/orca_parity/runner/resource_item_ignore.rs`.
- **Referenced 3MF resource-part build omission** - `crates/ares-core/src/project/model_xml.rs`, `crates/ares-core/src/project/load/graph.rs` (`Format/bbs_3mf.cpp:1780-1817`, `5612-5687`, `5323-5327`) -> `crates/ares-cli/tests/orca_parity/runner/resource_part_build.rs`.
- **SAFC coupled model** - `crates/ares-core/src/project_slice/gcode_emit/small_area.rs`, `crates/ares-core/src/extrusions/small_area.rs` (`GCode.cpp:2548-2549,6304-6320`, `SmallAreaInfillFlowCompensator.cpp:27-114`) -> `crates/ares-cli/tests/orca_parity/option_coverage/safc_coverage.rs::safc_coupled_models_preserve_whole_output_and_segment_consumers`.
- **Non-finite feedrate typed error** - `crates/ares-core/src/slice_error.rs` (`NonFiniteFeedrate`), `crates/ares-core/src/project_slice/gcode_emit/motion/format.rs`, `crates/ares-cli/src/failure/mapping.rs` (`GCodeWriter.cpp:1683-1705`) -> `crates/ares-cli/tests/orca_parity/nonfinite_feedrate.rs`.

### G-code emission, travel, and machine output
- **By-object spiral per-object transition_out** - `crates/ares-core/src/project_slice/gcode_emit/layers/object_entry.rs` (`SpiralVase.cpp:120-121,154-165,205-216`, `GCode.cpp:3805-3806`) -> `crates/ares-cli/tests/orca_parity/spiral_byobject_transition.rs`.
- **Spiral vase object-start Z-only line** - `crates/ares-core/src/gcode_spiral_vase/project.rs` (`SpiralVase.cpp:131-141`, `GCode.cpp:5708,6367-6385`) -> `crates/ares-cli/tests/orca_parity/spiral_vase_object_start_z.rs`.
- **Spiral vase multi-copy admission** - `crates/ares-core/src/print/validate.rs` (`Print.cpp:1334-1341`) -> `crates/ares-cli/tests/orca_parity/spiral_vase_admission.rs`.
- **Extruded weight/volume totals** - `crates/ares-core/src/project_slice/gcode_emit/motion/options.rs`, `crates/ares-core/src/project_slice/gcode_emit/finish.rs` (`GCode.cpp:1675-1690,1648-1652,4638-4641`) -> `crates/ares-cli/tests/orca_parity/extruded_weight_totals.rs`.
- **Sequential template total** - `crates/ares-core/src/project_slice/gcode_emit/orchestration.rs` (`GCode.cpp:2484-2528,2890,4677-4684`) -> `crates/ares-cli/tests/orca_parity/sequential_template_layer_count.rs`.
- **Sequential origin-hop writer frame** - `crates/ares-core/src/project_slice/gcode_emit/layers/transition.rs`, `crates/ares-core/src/project_slice/gcode_emit/motion/origin.rs` (`GCode.cpp:7480-7506,8124-8128,5659-5669`) -> `crates/ares-cli/tests/orca_parity/sequential_template_layer_count.rs::sequential_origin_writer_frame_p1s_byobject_target`.
- **Auto-lift query frame** - `crates/ares-core/src/project_slice/gcode_emit/motion/auto_lift.rs` (`GCode.cpp:10643`, `needs_retraction:7604`) -> `crates/ares-cli/tests/orca_parity/auto_lift_query_frame.rs`.
- **Sequential origin-travel labels** - `crates/ares-core/src/project_slice/gcode_emit/motion/origin.rs` (`GCode.cpp:7466-7467,3321-3327`) -> `crates/ares-cli/tests/orca_parity/sequential_origin_label_flush.rs`.
- **Spiral hole projected split** - `crates/ares-core/src/project_slice/gcode_emit/motion/perimeter.rs` (`GCode.cpp:5754-5775`) -> `crates/ares-cli/tests/orca_parity/spiral_hole_projected_split.rs`.
- **Grid per-surface collections** - `crates/ares-core/src/project_slice/fill_entities/grid.rs` (`Fill.cpp:1326-1357`, `FillBase.cpp:161-182`) -> `crates/ares-cli/tests/orca_parity/runner/grid_surface_collections.rs`.
- **Avoid-crossing disable_once ordering** - `crates/ares-core/src/project_slice/gcode_emit/motion/state.rs` (`GCode.cpp:4448-4450,4498-4500,7429-7431,7444-7452`) -> `crates/ares-cli/tests/orca_parity/avoid_once_ankermake5.rs`.
- **MM flush_into_infill object-label envelope** - `crates/ares-core/src/project_slice/gcode_emit/motion/state/object_labels.rs` (`GCode.cpp:5482-5493`) -> `crates/ares-cli/tests/orca_parity/mm_flush_into_infill_labels.rs`.
- **Chamber writer-used extruder reduction** - `crates/ares-core/src/project_slice/gcode_emit/machine/temperature.rs` (`GCode.cpp:3008-3013,3037,3130-3133,3498-3499`, `GCodeWriter.cpp:192-212`) -> `crates/ares-cli/tests/orca_parity/chamber_used_extruder.rs`.
- **Exhaust-fan writer-used extruder reduction** - `crates/ares-core/src/project_slice/gcode_emit/machine/exhaust_fan.rs` (`GCode.cpp:3181-3196,3501-3516`) -> `crates/ares-cli/tests/orca_parity/exhaust_used_extruder.rs`.
- **Conditional scarf eligibility** - `crates/ares-core/src/project_slice/gcode_emit/motion/scarf/eligibility.rs` (`GCode.cpp:5777-5791`, `ExtrusionLoop.cpp:369-424`, `SeamPlacer.cpp:1083-1092`) -> `crates/ares-cli/tests/orca_parity/runner/scarf_conditional.rs`, `scarf_conditional_raft.rs`.
- **G4 timelapse-template current-filament context** - `crates/ares-core/src/project_slice/gcode_emit/timelapse.rs` (`GCode.cpp:4672-4674,5167`) -> `crates/ares-cli/tests/orca_parity/runner/compatible_regions/tool_templates/timelapse_context.rs`.
- **G4 layer-template current-filament context** - `crates/ares-core/src/project_slice/gcode_emit/layer_gcode.rs` (`GCode.cpp:4639-4641,4682-4684`) -> `crates/ares-cli/tests/orca_parity/runner/compatible_regions/tool_templates/layer_context.rs`.
- **G4 first-layer sequence** - `ToolOrdering::apply_first_layer_order` and `GCode.cpp:3118` -> `crates/ares-cli/tests/orca_parity/option_coverage/first_layer_sequence.rs::g4_first_layer_sequence_orders_actual_wall_tools`.
- **G4 other-layer sequence count** - `GCode.cpp` sequence count and nil footer consumers -> `crates/ares-cli/tests/orca_parity/other_layers_print_sequence.rs`.
- **G4 Manual-map slice** - `ToolOrdering` physical-map consumers and `GCode` timelapse/label lifecycle (`ToolOrdering.cpp:1275-1312`, `GCode.cpp:5289-5308,5478-5494`) -> `crates/ares-cli/tests/orca_parity/runner/filament_map_tests.rs`.
- **TiQ2 complete-output parity** - `crates/ares-core/src/project_slice/gcode_emit/finish.rs` (`GCode.cpp:3481-3491`, `PlaceholderParser.cpp:827,915`) -> `crates/ares-cli/tests/orca_parity/runner/tiq2_footer_dispatch_whole_file.rs`, `tiq2_footer_template_slot_dispatch.rs`.
- **BBL Type1 wipe tower** - `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/` (`Print.cpp:3290-3571`, `WipeTower.cpp::generate_new/tool_change_new/finish_layer_new`) -> `crates/ares-cli/tests/orca_parity/type1_compacted_exit.rs` and the `type1_*.rs` suite.
- **X2D-FM dual-nozzle flush-matrix preparation** - flush-matrix preparation path (`GCode.cpp` dual-nozzle matrix setup) -> `crates/ares-cli/tests/orca_parity/runner/flush_matrix_cli_reconstruction.rs`.
- **O8-X2D-SCALAR closed contract** - documented unsupported-input contract (`GCode.cpp:5596-5614`) -> `crates/ares-cli/tests/orca_parity/runner/flush_matrix_cli_reconstruction.rs::flush_matrix_cli_reconstruction_scalar_four_cell_input_fails_exactly_at_the_cli`.
- **`GCodeProcessor::process_M205` machine limits** - `crates/ares-core/src/project_slice/gcode_emit/processor/motion/` (`GCodeProcessor.cpp:5236-5265,2087-2098,3987-3989,4347-4349,5726-5740`) -> `crates/ares-cli/tests/orca_parity/m205.rs`.

### Painting, perimeters, infill, brims, and seams
- **GUI painted fuzzy skin** - `crates/ares-core/src/project_slice/region_slices/painted/fuzzy.rs` (`PrintObjectSlice.cpp:1033-1141`, `MultiMaterialSegmentation.cpp:2211-2226`, `FuzzySkin.cpp:561-684`) -> `crates/ares-cli/tests/orca_parity/painted_fuzzy.rs`.
- **Painted MMU to beam call order** - `crates/ares-core/src/project_slice/region_slices/painted/mod.rs` (`PrintObjectSlice.cpp:1207-1243`, `MultiMaterialSegmentation.cpp:2169-2207`) -> `crates/ares-cli/tests/orca_parity/painted_beam.rs`.
- **Painted side-layer cutting** - `crates/ares-core/src/project_slice/region_slices/painted/cut.rs` (`MultiMaterialSegmentation.cpp:1144-1168,2169-2207`) -> `crates/ares-cli/tests/orca_parity/painted_side_cut.rs`.
- **Painted MMU consumed chain** - `crates/ares-core/src/project_slice/region_slices/painted/` (`MultiMaterialSegmentation.cpp:491-588,614-956,59-479,1527-1822,1181-1472,1825-1870`, `Point.hpp:506-659`) -> `crates/ares-cli/tests/orca_parity/paint_color.rs`.
- **Arachne fuzzy-skin junctions** - `crates/ares-core/src/project_slice/perimeters/arachne/fuzzy/` (`PerimeterGenerator.cpp:2095,2125`, `FuzzySkin.cpp:223-291,345-558,685-814`) -> `crates/ares-cli/tests/orca_parity/arachne_fuzzy_f1.rs`, `arachne_fuzzy_f2.rs`.
- **Arachne alternate extra wall** - `crates/ares-core/src/project_slice/perimeters/arachne/walls.rs`, `config.rs` (`PerimeterGenerator.cpp:2131-2144,2163-2175`) -> `crates/ares-cli/tests/orca_parity/arachne_alternate_extra_wall.rs`.
- **Default Voronoi detection/rotation repair** - `crates/ares-core/src/geometry/voronoi/`, `crates/ares-core/src/arachne/trapezoidation/voronoi.rs` (`Geometry/Voronoi.cpp:28-362`, `Geometry/MedialAxis.cpp:458-460`) -> `crates/ares-cli/tests/voronoi_incident_native.rs`, `crates/ares-cli/tests/orca_parity/runner/arachne_voronoi_repair.rs`.
- **P1S ByLayer brim area boundary** - `crates/ares-core/src/project_slice/gcode_emit/brim.rs` (`Brim.cpp:569-576,662-679`) -> `crates/ares-cli/tests/orca_parity/p1s_bylayer_brim.rs`.
- **OuterOnly contour and hole exclusion** - `crates/ares-core/src/brims/outer.rs` (`Brim.cpp:448-570,661-711,903-904`) -> `crates/ares-cli/tests/orca_parity/outer_only_brim.rs`.
- **OuterAndInner combined brim** - `crates/ares-core/src/brims/combined.rs` (`Brim.cpp::outer_inner_brim_area`) -> `crates/ares-cli/tests/orca_parity/outer_inner_brim.rs`.
- **Inner-only hole brim** - `crates/ares-core/src/brims/inner.rs` (`Brim.cpp::outer_inner_brim_area`) -> `crates/ares-cli/tests/orca_parity/inner_only_brim.rs`.
- **Per-object skirt guard inventory** - `crates/ares-core/src/project_slice/gcode_emit/skirt/generate.rs` (`Print.cpp:2780-2977,2551-2556`) -> `crates/ares-cli/tests/orca_parity/per_object_skirt_support_raft.rs`, `skirt_per_object_tower_control.rs`, `per_object_skirt_brim_types.rs`, `per_object_skirt_combine.rs`.
- **spRear/back candidate alignment** - `crates/ares-core/src/project_slice/seam_placement/alignment.rs` (`SeamPlacer.cpp:777-779,839-841,917-928,1364-1366,1486-1492`) -> `crates/ares-cli/tests/orca_parity/runner/seam_rear.rs`.
- **Physical seam candidate plane** - `crates/ares-core/src/project_slice/seam_placement.rs` (`SeamPlacer.cpp:1014-1040`, `PrintObjectSlice.cpp:24-75`) -> `crates/ares-cli/tests/orca_parity/runner/seam_physical_plane.rs`.
- **Support-base extension priority** - `crates/ares-core/src/fill/base_support/extend.rs` (`FillBase.cpp:1834-1948,1915`) -> `crates/ares-cli/tests/orca_parity/support_base_extension_priority.rs`.
- **Printable-height bounded coverage** - BuildVolume/Print validation path (`Print.cpp` printable-height checks) -> `crates/ares-cli/tests/orca_parity/option_coverage/printable_height/loaded.rs`, `scene.rs`.
- **G2 clearance/height harness coverage** - no production edit (`docs/architecture/option-g2-clearance-height-coverage.md`) -> `crates/ares-cli/tests/orca_parity/option_coverage/clearance/geometry.rs::g2_sequential_consumer_boundaries`.
- **Stock signal audit (docs only)** - twelve Native-nondeterministic cases documented, no runtime test admitted (`docs/architecture/2026-10-09-stock-signal-runtime-admission.md`).

### Completed bounded rewrite slices
- **Prusa terminal wipe segments** - `crates/ares-core/src/project_slice/gcode_emit/motion/travel/wipe_path.rs` (`GCode.cpp:440-488`, `Polyline.cpp:22-31`) -> wipe/retraction parity suite (`type1_zero_ramming_wipe_path.rs`, `wipe_inward.rs`).
- **re3D common travel boundary** - `crates/ares-core/src/project_slice/gcode_emit/motion/path/avoid_crossing/router/closest_lines.rs` -> `crates/ares-cli/tests/orca_parity/closest_lines_runtime.rs::two_extruder_closest_lines_matches_native`.
- **Classic extra-overhang perimeters** - `crates/ares-core/src/project_slice/perimeters/classic/extra_perimeters/` (`PerimeterGenerator.cpp:677-1109,1672`) -> `crates/ares-cli/tests/orca_parity/arachne_extra_overhang_call.rs`, vendor-stock parity cases.
- **Qidi Grid collection ordering** - `crates/ares-core/src/project_slice/fill_entities/grid.rs` (`Fill.cpp:1324-1325`, `FillBase.cpp:164,183-185`, `FillRectilinear.cpp:3422-3446`) -> `crates/ares-cli/tests/orca_parity/option_coverage/fill_grid.rs`, `runner/grid_surface_collections.rs`.
- **Sparse-anchoring centered reference** - `crates/ares-core/src/project_slice/prepare_infill/bridge_over_infill/sparse_anchoring/` -> `crates/ares-cli/tests/orca_parity/runner/lateral_bridge_anchoring.rs`.
- **Vendor stock fill-reference repair** - `crates/ares-core/src/project_slice/fill_entities/generate.rs` -> `crates/ares-cli/tests/orca_parity/runner/vendor_profile_compatibility.rs`.
- **Thin-tip support fill connection** - `crates/ares-core/src/fill/base_support/mark.rs` (`FillBase.cpp:1352-1429,741-845`) -> `crates/ares-cli/tests/orca_parity/support_base_extension_priority.rs`, support fill parity cases.
- **Filament ironing speed emission** - `crates/ares-core/src/project_slice/gcode_emit/motion/options/build/fields/assemble.rs` (`GCode.cpp` region/process speed selection) -> `crates/ares-cli/tests/orca_parity/option_coverage/region_speed_emission.rs`.
- **Support-interface fan requests** - `crates/ares-core/src/project_slice/gcode_emit/motion/fan.rs`, `crates/ares-core/src/project_slice/gcode_emit/cooling/role_fans.rs` -> `crates/ares-cli/tests/orca_parity/option_coverage/normal_support_output/interface_fan.rs::support_interface_fan_preserves_complete_output_and_role_speed`.
- **Ironing fan requests** - `crates/ares-core/src/project_slice/gcode_emit/motion/fan.rs`, `crates/ares-core/src/project_slice/gcode_emit/cooling/role_fans.rs` -> `crates/ares-cli/tests/orca_parity/option_coverage/ironing_fan.rs::ironing_fan_preserves_complete_output_and_role_speed`.

### Selective WIP and preview continuations
- **Adaptive PA emitter/filter** - `crates/ares-core/src/project_slice/gcode_emit/adaptive_pa/` (`AdaptivePAProcessor`, interpolators, marker consumers) -> `crates/ares-cli/tests/orca_parity/adaptive_pressure_advance.rs`, `adaptive_pressure_advance/{residual_witness,sloped_loop,scarf_ramp}.rs`.
- **Type2 tower planning/emission** - `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/` (`WipeTower2`, `WipeTowerIntegration`) -> `crates/ares-cli/tests/orca_parity/smooth_type2_tower.rs`, `type2_tower_entry_z.rs`, `type2_tower_approach_feedrate.rs`.
- **Initialized bridge candidate traversal and mesh affine arithmetic** - `crates/ares-core/src/geometry/` bridge/mesh affine code (`ARD-0075`, `ARD-0076`) -> `crates/ares-cli/tests/orca_parity/option_coverage/initialized_bridge_direction.rs::initialized_equal_cost_bridge_matches_complete_output`, `runner/mesh_edge_pairing.rs`, `runner/mesh_odd_order_admission.rs`.
- **Type2 enable_prime_tower=1 verification (docs only)** - no production change; [measured gate and exact output](architecture/type2-tower-activation.md).
- **Web preview and overrides (M853/M854)** - `crates/ares-vgcode/src/convert.rs`, `crates/ares-core/src/options/overrides.rs` (`GCodeProcessorResult::moves`, `LibVGCodeWrapper::convert`, `ConfigBase::set_deserialize`) -> `crates/ares-vgcode/tests/convert.rs`, `crates/ares-cli/tests/cli_overrides.rs`.
- **ColorChange / M600 preview continuation** - `crates/ares-core/src/gcode_processor.rs`, `crates/ares-core/src/project_slice/gcode_emit/processor.rs`, `crates/ares-vgcode/src/filament_legend.rs`, `crates/ares-vgcode/src/input_data.rs` -> `web/e2e/colorChange.spec.ts`, `crates/ares-vgcode/tests/color_print.rs`.
- **Tool-position Time row** - `crates/ares-vgcode/src/` (`libvgcode::ViewerImpl::get_estimated_time_at`, `ViewerImpl.cpp:1461-1465`) -> `web/e2e/markerTimeFormat.spec.ts`, `crates/ares-vgcode/tests/marker_time.rs`.
- **Preview Acceleration / Jerk / Pressure Advance** - `crates/ares-core/src/project_slice/gcode_emit/processor/moves/dynamics.rs`, `crates/ares-vgcode/src/convert.rs`, `web/app/src/preview/ToolPosition.tsx`, `LegendRange.tsx` -> `web/e2e/slice.spec.ts`, `web/e2e/toolPosition.ts`, `web/e2e/colorRanges.ts`.
- **Earlier milestone and task records** - M1-M852 and 22O.1-22O.247 are closed; per-slice records live in git history, their linked ARDs, and the `orca_parity` suite.

## Open

Remaining gaps are ordered by the ranked gap inventory. Every open item keeps the future-milestone gate: spec first with the named upstream boundary and Ares destination, then a public parity test against Native, then the bounded implementation.

### P0 known gap: `--repair --export-3mf`
- **Upstream boundary:** `MeshRepair.cpp` repair transform (`repair_its`, `exact_cleanup`) behind the Native repair/export route; routes in `docs/architecture/cli-repair-multi-shell.md`.
- **Ares destination:** `crates/ares-cli/src/export_3mf`, `crates/ares-core/src/project/domain/repair.rs`, and the CLI repair action.
- **Exit criteria:** port the repair transform shared with `exact_cleanup` or return a typed refusal until ported; add a public parity or refusal test for `--repair --export-3mf`; remove the silent no-op; unchanged exact-single-shell repair behavior; formatting, Clippy all targets, and CI parity lanes pass.

### P1: 3MF Save writer
- **Upstream boundary:** `Format/bbs_3mf.cpp` `_BBS_3MF_Exporter` (`:6171,6292,6318,6418,6912`) and `Plater.cpp:9126-9240`.
- **Ares destination:** `crates/ares-core/src/project/export/` (`saved.rs`, `saved_assets.rs`, `geometry/`, `package.rs`) and the web/plater Save route plus `--export-3mf`.
- **Exit criteria:** save layer ranges, brim ear points, modifier/negative/enforcer/blocker volumes, painted facets, and partial cut families through the source-cited exporter; add public saved-3MF complete-output parity tests for each admitted shape; preserve current `--export-3mf` controls; no Ares-owned scene-writer abstraction remains.

### P1: Mesh repair
- **Upstream boundary:** `MeshRepair.cpp` repair pipeline (`repair_its` and open/holed shell, local self-intersection, multi-shell, CGAL orient fallback paths at `:255-263,850-948,1083-1180`).
- **Ares destination:** `crates/ares-core/src/stl/repair.rs`, `crates/ares-core/src/project/domain/repair.rs`, and `crates/ares-core/src/project/export_stl/repair/`.
- **Exit criteria:** port the named repair stages beyond the exact single-shell branch; add public fixtures for broken downloaded STL shapes and repair controls; match Native repaired output or typed refused contracts exactly; no heuristic replacement.

### P1: Filament grouping contexts
- **Upstream boundary:** `FilamentGroup.cpp:1053-1268,1094,1342`, `MultiNozzleUtils.*`, `ToolOrdering.cpp:1799-1916`, and `Print.cpp:170-216,3700-3711`.
- **Ares destination:** `crates/ares-core/src/options/filament_map_recommend.rs`, `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/`, and the layered nozzle-group modules.
- **Exit criteria:** port dynamic map, filament switcher, more than two nozzle diameters, TPU policy, by-object auto grouping, dynamic/layered multi-nozzle grouping, and AMS preload; public parity tests for each context; stock H2D/H2C-class cases pass whole-output official/seeded lanes; deferred contexts remain explicit typed refusals.

### P2: Wipe tower remainder
- **Upstream boundary:** `GCode/WipeTower2.cpp:576-1231`, `Print.cpp:1499-1584,3639,1697-1726,2443-2447`, `WipeTower.cpp:5563-5565`, `MultiNozzleUtils.cpp:380-464`, and `GCode.cpp:1785`.
- **Ares destination:** `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/` (`type1/`, `type2/`, `emit.rs`, `plan.rs`).
- **Exit criteria:** port the timing counter, compacted tower and post-plan clearance from actual extrusions, clearance warnings, mixed-filament footprint, Type1 per-layer nozzle grouping, and the second `travel_to_tower_gap` call site; public complete-output tests cover timer, compacted, warning, mixed, and Type1 cases; existing Type1/Type2 controls unchanged.

### P2: G-code processor writer remainder
- **Upstream boundary:** `GCodeProcessor.cpp:682-960,1951,1992,2164-2189,6367-6375`, `GCode.cpp:2392-2430,2502-2504,3342-3345`, `PlaceholderParser.cpp:1188-1310,1361,1830-1840,2343-2345`, and `GCode/TimelapsePosPicker.cpp:42,585-683`.
- **Ares destination:** `crates/ares-core/src/gcode_processor.rs`, `crates/ares-core/src/project_slice/gcode_emit/processor/`, and `crates/ares-core/src/project_slice/gcode_emit/placeholders.rs`.
- **Exit criteria:** port stealth times and M73 silent values, VM104/VM109 and `skippable_part_time`, exact-word G29 dispatch, per-extruder printable-height checks, hotend preheat and switcher target cap, by-object layer-count dedupe, instance tie order beyond 16, per-object `cal_most_used_extruder`, placeholder parser gaps, and the timelapse position picker cases; each receives public Native parity tests; finite/zero controls keep exact bytes.

### P2: Plater/model ops and CLI transforms
- **Upstream boundary:** `CutUtils.cpp`, `ModelArrange.cpp:77-106`, `GLGizmoAlignment.cpp`, and `OrcaSlicer.cpp` action handlers for `--cut*`, `--align-xy`, `--copy`, `--scale-to-fit`, `--export-obj`, and `--export-amf`.
- **Ares destination:** `crates/ares-core/src/project/domain/` (`cut.rs`, `instance_split.rs`, `placement.rs`, `assembly.rs`) and `crates/ares-cli/src/args/` plus action dispatch.
- **Exit criteria:** confirm what Native v2.5.0 executes for each action; port cut/split on multi-volume objects, fill bed, align in parts mode, and the named CLI transforms with public Native parity or typed-refusal tests; unsupported actions never silently succeed.

### P2: Support remainder
- **Upstream boundary:** `TreeSupport3D.cpp:2386-2391`, `TreeSupport.cpp:2343-2585`, `Fill.cpp`, and `Print.cpp:2337-2345`.
- **Ares destination:** `crates/ares-core/src/project_slice/support_material/tree/` and `crates/ares-core/src/fill/`.
- **Exit criteria:** port organic merge parallel scheduling, tree roof `roof_base_areas`/`first_base_roof_area`, spiral-vase multi-material per-object check, and native Fill exception-to-exit-code mapping; public complete-output tests for each; thread-count-independent or native-matched scheduling result recorded; no comparator relaxation.

### P2: Slicedata
- **Upstream boundary:** `Print.cpp:6760-6820` (`support_layers`), `Print.cpp:6209-6220` (`unsupported_bridge_edges`), and multi-object cache loads.
- **Ares destination:** `crates/ares-core/src/project_slice/slicedata/` (`capture.rs`, `json.rs`, `load.rs`, `model.rs`).
- **Exit criteria:** export non-empty support layers and unsupported bridge edges, support multi-object and shared-object cache loads and zero-layer caches; public slicedata parity/refusal tests; existing single-object and populated-cache controls unchanged.

### P3: Exclusion-volume travel avoidance
- **P3 reason:** activates only for new `bed_exclude_volumes` / `extruder_bed_exclude_volumes` collision-volume keys (`PrintConfig.cpp:1063-1088`); legacy `bed_exclude_area` is `MaterialKeepout` and filtered out (`ExclusionVolumeTravelAvoidance.cpp:456-457`), and no shipped profile defines the new keys.
- **Upstream boundary:** `GCode/ExclusionVolumeTravelAvoidance.cpp`, `GCode/ExclusionVolumePathCheck.cpp`, and `GCode.cpp:2858,8399,10438-10619`; `bed_exclude_area` consumers `GCode.cpp:341,6064-6065` (new in v2.5.0).
- **Ares destination:** `crates/ares-core/src/options/bed_exclusion.rs` and `crates/ares-core/src/project_slice/gcode_emit/motion/path/avoid_crossing/` plus the travel emitter.
- **Exit criteria:** add public Native complete-output tests for explicit collision-volume rerouting, no-rebuild path check, and inactive legacy controls; port init/extruder selection and route behavior without comparator waivers; official/seeded whole-output parity and pinned gates pass.

### P3: Adaptive volumetric speed and PA calibration (partial roadmap carryovers)
- **Upstream boundary:** `GCode.cpp:9180,9569-9574` (`calc_max_volumetric_speed` and fitted/user cap) for adaptive volumetric fit; `GCode.cpp:3431,3892,6722-6742`, `Print.cpp:423-426`, `calib.hpp`, `calib.cpp` for PA calibration and `is_pa_calib` exemption.
- **Ares destination:** `crates/ares-core/src/project_slice/gcode_emit/motion/path.rs` and speed option builders; `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/` plus a new source-cited PA calibration module.
- **Exit criteria:** adaptive volumetric fit remains partial until the fitted cap intersects the user cap in emission and `option_coverage/adaptive_volumetric_coverage.rs` exercises real effects; PA calibration remains partial until `calib_mode`/Line/Pattern/Tower modes and the `is_pa_calib` exemption are ported; public Native complete-output tests for both; `docs/architecture/adaptive-pa-deferred-r2-spec.md` stubs close with the implementation.

### P3: Belt printers
- **Upstream boundary:** `BeltTransform.cpp:48-84`, `BeltSliceStrategy.cpp`, `BeltBrim.cpp`, `BeltPurge.cpp`, `BeltGCode`, `BeltKinematics.hpp:23-27`, and `calib.cpp:891-904`.
- **Ares destination:** `crates/ares-core/src/project_slice/belt/` (`brim`, `kinematics`, `volume_admission`, G-code preview back-transform).
- **Exit criteria:** close the admitted belt admission gaps, arrangement (`prepare_belt_regions`, `is_belt`, `project_bed_material_keepouts`), preview back-transform, multi-placement support/brim, spiral vase with support, adaptive layer height, and belt PA calibration; public belt complete-output tests cover each machine profile; no unsupported layout silently succeeds.

### P3: Formats and GUI-model features
- **Upstream boundary:** `Format/bbs_3mf.cpp:1881-1950,4118-4134`, `Format/STEP.cpp`, and the Emboss/CutSurface/Texture*/CAD/Measure/MeshBoolean upstream areas.
- **Ares destination:** `crates/ares-core/src/project/export/geometry/`, `crates/ares-core/src/project/model_xml.rs`, `crates/ares-core/src/cad/`, and the web model-operation surfaces.
- **Exit criteria:** port production-extension sub-models, external component targets, build-item `p:path`, per-triangle material indices, 3MF object types, non-finite component transforms, STEP colours/materials/PMI, and the named GUI-model features in separate source-cited slices; each slice carries public parity or typed-refusal tests; no large-bang GUI abstraction.

### P3: Config
- **Upstream boundary:** `PresetCacheFormat.cpp`, `PublishSettings`, `Config.cpp:994-998`, `GCode.cpp:6609`, and the user/subscribed bundle and per-layer config-column paths.
- **Ares destination:** `crates/ares-core/src/options/`, `crates/ares-core/src/profiles/`, and `crates/ares-core/src/project/`.
- **Exit criteria:** port the binary preset cache, publish settings, user/subscribed bundles, mixed-type array handling, legacy cumulative keys where impact is real, and per-layer config columns after per-layer nozzle grouping; public parity/refusal tests for each admitted key; existing preset loading controls unchanged.

### Global acceptance exit (roadmap carryover)
- **Upstream boundary:** all source-owned domains across OrcaSlicer v2.5.0 (`40ecc66f7`).
- **Ares destination:** the complete `orca_parity` official and seeded CI lanes plus the stock/Option inventory audits.
- **Exit criteria:** range min/max/interior and active-dependency coverage have their complete source-owned witnesses; a fresh non-empty all-PASS full inventory passes unchanged complete comparators and Tier-1 verification; raw Native errors, crashes, and incomplete domains are not counted as PASS; completed individual closures do not substitute for this global exit.
