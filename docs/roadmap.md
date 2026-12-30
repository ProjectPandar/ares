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

- **Exclusion-volume travel avoidance** - `crates/ares-core/src/project_slice/gcode_emit/motion/exclusion.rs`, `crates/ares-core/src/project_slice/gcode_emit/motion/origin.rs`, `crates/ares-core/src/project_slice/gcode_emit/motion/path/start_travel/approach.rs`, `crates/ares-core/src/project_slice/gcode_emit/motion/toolchange_position.rs` (`ExclusionVolumeTravelAvoidance.cpp`, `ExclusionVolumeGeometry.cpp`, `GCode.cpp:2858,4690,8397-8428,10435-10620`) -> `crates/ares-cli/tests/orca_parity/runner/brim_bed_exclusion/`, `crates/ares-core/tests/exclusion_volume_travel_avoidance.rs`.

### Painting, perimeters, infill, brims, and seams
- **GUI painted fuzzy skin** - `crates/ares-core/src/project_slice/region_slices/painted/fuzzy.rs` (`PrintObjectSlice.cpp:1033-1141`, `MultiMaterialSegmentation.cpp:2211-2226`, `FuzzySkin.cpp:561-684`) -> `crates/ares-cli/tests/orca_parity/painted_fuzzy.rs`.
- **Painted MMU to beam call order** - `crates/ares-core/src/project_slice/region_slices/painted/mod.rs` (`PrintObjectSlice.cpp:1207-1243`, `MultiMaterialSegmentation.cpp:2169-2207`) -> `crates/ares-cli/tests/orca_parity/painted_beam.rs`.
- **Painted side-layer cutting** - `crates/ares-core/src/project_slice/region_slices/painted/cut.rs` (`MultiMaterialSegmentation.cpp:1144-1168,2169-2207`) -> `crates/ares-cli/tests/orca_parity/painted_side_cut.rs`.
- **Painted MMU consumed chain** - `crates/ares-core/src/project_slice/region_slices/painted/` (`MultiMaterialSegmentation.cpp:491-588,614-956,59-479,1527-1822,1181-1472,1825-1870`, `Point.hpp:506-659`) -> `crates/ares-cli/tests/orca_parity/paint_color.rs`.
- **Arachne fuzzy-skin junctions** - `crates/ares-core/src/project_slice/perimeters/arachne/fuzzy/` (`PerimeterGenerator.cpp:2095,2125`, `FuzzySkin.cpp:223-291,345-558,685-814`) -> `crates/ares-cli/tests/orca_parity/arachne_fuzzy_f1.rs`, `arachne_fuzzy_f2.rs`.
- **Arachne alternate extra wall** - `crates/ares-core/src/project_slice/perimeters/arachne/walls.rs`, `config.rs` (`PerimeterGenerator.cpp:2131-2144,2163-2175`) -> `crates/ares-cli/tests/orca_parity/arachne_alternate_extra_wall.rs`.
- **Default Voronoi detection/rotation repair** - `crates/ares-core/src/geometry/voronoi/`, `crates/ares-core/src/arachne/trapezoidation/voronoi.rs` (`Geometry/Voronoi.cpp:28-362`, `Geometry/MedialAxis.cpp:458-460`) -> `crates/ares-cli/tests/orca_parity/paint_color.rs`, `crates/ares-cli/tests/orca_parity/runner/arachne_voronoi_repair.rs`.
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

Remaining gaps keep the future-milestone gate: spec first with the named upstream boundary and Ares destination, then a public parity test against Native, then the bounded implementation.

### Repair export and mesh repair
- **Upstream boundary:** `MeshRepair.cpp` repair transform (`repair_its`), open/holed shell, local self-intersection, multi-shell and CGAL orient fallback paths; route order in `docs/architecture/cli-repair-soup-order.md` and `docs/architecture/cli-repair-multi-shell.md`.
- **Ares destination:** `crates/ares-cli/src/export_3mf`, `crates/ares-core/src/project/domain/repair.rs`, `crates/ares-core/src/stl/repair.rs` and `crates/ares-core/src/project/export_stl/repair/`.
- **Exit criteria:** port the shared repair stages and `--repair --export-3mf` transform beyond the exact single-shell branch, or return a typed refusal until ported; add public broken-STL and parity/refusal fixtures; remove the silent no-op; match Native repaired output or typed refusals exactly; no heuristic replacement.

### 3MF Save writer
- **Upstream boundary:** `Format/bbs_3mf.cpp` `_BBS_3MF_Exporter` and `Plater.cpp:9126-9240`.
- **Ares destination:** `crates/ares-core/src/project/export/` (`saved.rs`, `saved_assets.rs`, `geometry/`, `package.rs`) and the web/plater Save route plus `--export-3mf`.
- **Exit criteria:** save layer ranges, brim ear points, modifier/negative/enforcer/blocker volumes, painted facets, and partial cut families through the source-cited exporter; add public saved-3MF complete-output parity tests for each admitted shape; preserve current `--export-3mf` controls; no Ares-owned scene-writer abstraction remains.

### Filament grouping contexts
- **Upstream boundary:** `FilamentGroup.cpp:1053-1268,1094,1342`, `MultiNozzleUtils.*`, `ToolOrdering.cpp:1799-1916`, and `Print.cpp:170-216,3700-3711`.
- **Ares destination:** `crates/ares-core/src/options/filament_map_recommend.rs`, `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/`, and the layered nozzle-group modules.
- **Exit criteria:** port dynamic map, filament switcher, more than two nozzle diameters, TPU policy, by-object auto grouping, dynamic/layered multi-nozzle grouping, and AMS preload; public parity tests for each context; stock H2D/H2C-class cases pass whole-output official/seeded lanes; deferred contexts remain explicit typed refusals.

### Slicedata export
- **Upstream boundary:** `Print.cpp:6760-6820` (`support_layers`) and `Print.cpp:6209-6220` (`unsupported_bridge_edges`).
- **Ares destination:** `crates/ares-core/src/project_slice/slicedata/` (`capture.rs`, `json.rs`, `load.rs`, `model.rs`).
- **Exit criteria:** export non-empty support layers and unsupported bridge edges; add public slicedata parity/refusal tests; keep cache-load and populated-cache controls unchanged.

### 3MF non-finite component transforms
- **Upstream boundary:** `Format/bbs_3mf.cpp:1881-1950,4118-4134` component transform parsing and model assembly.
- **Ares destination:** `crates/ares-core/src/project/model_xml.rs` and `crates/ares-core/src/project/export/geometry/`.
- **Exit criteria:** match Native `--info` and slicing behavior for non-finite component transforms and add a public parity test; keep valid component imports unchanged.

### Calibration menu: temperature tower and remaining calibration prints
- **Goal:** port the Calibration menu's preparation and active-session G-code behaviour so the browser can run calibration prints and match OrcaSlicer's prepared project and complete G-code.
- **Upstream boundary:** `src/libslic3r/calib.hpp`, `calib.cpp`, `Print.hpp/Print.cpp` (`set_calib_params`), the calibration hooks in `GCode.cpp`, and the exact preparation routines and dialog texts in `src/slic3r/GUI/Plater.cpp`, `CalibUtils.cpp`, `calib_dlg.cpp` and `MainFrame.cpp`; each slice records its exact lines in its architecture record.
- **Ares destination:** `crates/ares-core/src/calibration/`, `crates/ares-core/src/project_slice/gcode_emit/calibration/`, `crates/ares-core/src/plater/calibration.rs`, `crates/ares-wasm/src/plater/calibration.rs`, the web menu/dialogs and lazily loaded model files, and `tools/chain-probe/calibration.nix`.
- **Order:** shared state/probe + temperature tower (upright, then belt sectioned/overhang) → pressure advance tower → pattern → line → flow ratio → max volumetric speed → retraction → VFA → input shaping frequency and damping → cornering. Device/`Auto_PA_Line` workflows are deferred.
- **Exit criteria:** each slice has an architecture record, prepared settings/placement compared with original-derived values, complete-G-code parity in official and seeded lanes, browser e2e for its menu/dialog, no output change without calibration, and all Tier-1 checks pass.
- **Settled slices:** temperature tower (slice 1), pressure-advance tower (slice 2), and pressure-advance Line/Pattern (slice 3, `docs/architecture/calibration-pa-line-pattern.md`).

### Global acceptance exit
- **Upstream boundary:** all source-owned domains across OrcaSlicer v2.5.0 (`40ecc66f7`).
- **Ares destination:** the complete `orca_parity` official and seeded CI lanes plus the stock/Option inventory audits.
- **Exit criteria:** range min/max/interior and active-dependency coverage have their complete source-owned witnesses; a fresh non-empty all-PASS full inventory passes unchanged complete comparators and Tier-1 verification; raw Native errors, crashes, and incomplete domains are not counted as PASS; completed individual closures do not substitute for this global exit.

### Not reachable from the command line or web app
- **Wipe tower timing counter:** `WipeTower2.cpp:1015` only copies `elapsed_time` into the tower result; no CLI/web consumer reads it.
- **Stealth times and M73 silent values:** `GCodeProcessor.cpp:798-810,1413-1414,2827-2828` never enable the Stealth time mode.
- **`skippable_part_time`:** `GCodeProcessor.cpp:644-647` records that it has no G-code-emitting consumer.
- **Switcher target cap:** `GCodeProcessor.cpp:2168-2190,3168-3169` gates on a value absent from the static config path; the CLI flag does not reach the branch.
- **PA calibration modes and `is_pa_calib` exemption:** `MainFrame.cpp:4711-4727` and `calib_dlg.cpp:144-384` open the GUI calibration dialog; `OrcaSlicer.cpp` has no `calib_mode`/`set_calib` CLI entry, and `Plater.cpp:21280` is the calibration wizard.
- **Public complete-output tests for PA calibration:** no CLI or web project producer can author `calib_mode` (same GUI-only path; `Print.cpp:423-426`).
- **Belt PA calibration:** the same GUI-only calibration dialog (`calib_dlg.cpp:144-384`) plus `calib.cpp:891-904`; no CLI/web producer.
- **STEP colours, materials and PMI:** `Format/STEP.cpp:503-522,556-680` reads names and meshes only; no colour/material/PMI model or output path exists.
- **Emboss:** `GLGizmosManager.cpp:255` registers `GLGizmoEmboss`; the web toolbar only lists it as disabled (`web/app/src/viewport/PlaterToolbar.tsx:19-45`) and no CLI option exists.
- **CutSurface:** `libslic3r/CutSurface.cpp:561` is called only from Emboss GUI jobs (`GUI/Jobs/EmbossJob.cpp:497,519`); the web toolbar does not open it.
- **Texture displacement/painting/colour:** `GLGizmosManager.cpp:254` registers the GUI gizmo; `web/app/src/viewport/PlaterToolbar.tsx:19-45` keeps it outside the six implemented web modes.
- **CAD design:** `SLIC3R_CAD` gates the preference (`Preferences.cpp:1839-1843`) and design panel (`Plater.cpp:10294-10302`); no CLI action or web design surface exists.
- **Measure:** `GLGizmosManager.cpp:257` registers `GLGizmoMeasure`; `web/app/src/viewport/PlaterToolbar.tsx:19-45` does not implement it and no CLI option exists.
- **Mesh Boolean:** `GLGizmosManager.cpp:248` registers `GLGizmoMeshBoolean`; `web/app/src/viewport/PlaterToolbar.tsx:19-45` does not implement it and no CLI option exists.
- **Publish settings:** `MainFrame.cpp:2014` and `Tab.cpp:6350` are GUI-only publish/allowlist consumers; no CLI/web publish dialog exists.
- **Adaptive PA calibration spec stub:** the calibration admission blocker is unreachable for the same GUI-only reason (`Plater.cpp:12644,13215`; no `OrcaSlicer.cpp` entry); the spec now marks it unreachable rather than an open implementation obligation.

### Closed by this audit
- Wipe tower remainder: compacted/post-plan clearance, warnings, mixed footprint, Type 1 grouping, second gap travel and controls verified by `print_validation::compacted_tower_post_plan`, `print_validation/tower_clearance_warnings.rs`, the H2C layered Type 1 test, `wipe_tower2_gap_travel.rs` and the paired fixture runs.
- G-code processor remainder: VM104/VM109 and exact G29 (`runner/processor_exact_dispatch.rs`), preheat (`runner/h2d_cross_head.rs`), by-object layer counts, `cal_most_used_extruder`, placeholders and timelapse picker (`smoke/custom_gcode_timelapse.rs`, `timelapse_picker_remainder.rs`); the two missing public tests are `gcode_printable_area.rs::extruder_printable_height_rejects_like_native` and `print_order_as_obj_list.rs::seventeen_instances_no_check_match_native`.
- Plater/model operations: multi-volume cut/split, fill bed, parts align and web bindings (`plater_cut.rs`, `plater_split`, `plater_fill_bed.rs`, `plater_align_parts.rs`, `plater_web_bindings.rs`) and typed unknown-old-transform refusal (`cli_unknown_option::native_transform_flags_are_unknown_options`).
- Support remainder: organic scheduling affinity check, tree roof areas, spiral-vase object rejection and Fill exit mapping (`tree_support/roof_layers.rs`, `print_validation/spiral_vase.rs`, `sweep_parity/large_models`, and the single-vs-four-CPU equal-hash run).
- Slicedata cache loads: multi-object, shared-object, zero-layer, object-form and refusal tests under `cli_slicedata_load`.
- Adaptive volumetric speed: fitted/user cap emission and real-effect coverage verified by `option_coverage/adaptive_volumetric_coverage.rs` and the on/off Native run.
- Belt printers: admission, arrangement keep-outs, preview back-transform (`ea83f26018`), support/brim, spiral rejection, adaptive layers and profile outputs verified by `belt_print/*`, `belt_printable_area.rs` and the paired belt runs.
- 3MF production import (except non-finite component transforms listed above): production-extension sub-models, external components, build-item `p:path`, per-triangle materials and object types verified by `runner/import_production_materials.rs` and the paired fixture runs.
- Config: binary preset cache, user/subscribed bundles, legacy cumulative keys and per-layer columns verified by `cli_export_user_presets`, the layered H2C test and `project_scalar_string_arrays.rs`; rejected arrays, presets and store-only `--plugins`/`--slicing-pipeline-plugin` verified by `project_scalar_string_arrays.rs::rejected_values_end_settings_like_native`, `bbl_malformed_settings.rs::malformed_array_presets_match_native` and `cli_plugin_values.rs::plugins_and_pipeline_plugin_values_match_native`.
- Preset loading controls and processor finite/zero controls remain unchanged, verified by the same preset/slicedata tests and the paired zero/finite runs.
