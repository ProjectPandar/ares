#[path = "../../../tests/support/direct_catalog.rs"]
pub(crate) mod direct_catalog;
pub(crate) mod plugin_perimeter_copies;
pub(crate) mod plugin_project;
#[path = "../../../tests/support/slice_project_plate.rs"]
pub(crate) mod slice_project_plate_support;
#[path = "../../../tests/support/slice_project_plate_validated.rs"]
pub(crate) mod slice_project_plate_validated_support;
#[path = "../../../tests/support/slice_project.rs"]
pub(crate) mod slice_project_support;

#[path = "adaptive_isolation.rs"]
mod adaptive_isolation;
#[path = "adaptive_layer_height.rs"]
mod adaptive_layer_height;
#[path = "ams_flush_recalculation.rs"]
mod ams_flush_recalculation;

#[path = "arachne_default_prisms.rs"]
mod arachne_default_prisms;
#[path = "auto_orientation.rs"]
mod auto_orientation;
#[path = "auto_orientation_core_appearance.rs"]
mod auto_orientation_core_appearance;
#[path = "auto_orientation_geometry.rs"]
mod auto_orientation_geometry;
#[path = "auto_orientation_instance.rs"]
mod auto_orientation_instance;
#[path = "bed_exclusion.rs"]
mod bed_exclusion;
#[path = "cached_mesh_splittable.rs"]
mod cached_mesh_splittable;
#[path = "cad_step_import.rs"]
mod cad_step_import;
#[path = "cancel_slice.rs"]
mod cancel_slice;
#[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
#[path = "catalog_vendor_error_order.rs"]
mod catalog_vendor_error_order;
#[path = "center_of_mass.rs"]
mod center_of_mass;
#[path = "compatible_print.rs"]
mod compatible_print;
#[path = "cubicon_empty_filament_colour.rs"]
mod cubicon_empty_filament_colour;
#[path = "custom_gcode_extruder_refusal.rs"]
mod custom_gcode_extruder_refusal;
#[path = "cut_section.rs"]
mod cut_section;
#[path = "cut_then_slice.rs"]
mod cut_then_slice;
#[path = "default_bed_type_resolution.rs"]
mod default_bed_type_resolution;
#[path = "embedded_config_order.rs"]
mod embedded_config_order;
#[path = "exclusion_volume_travel_avoidance.rs"]
mod exclusion_volume_travel_avoidance;
#[path = "fixed_filament_slots.rs"]
mod fixed_filament_slots;
#[path = "gcode_check_warnings.rs"]
mod gcode_check_warnings;
#[path = "gcode_processor_api.rs"]
mod gcode_processor_api;
#[path = "gcode_processor_end_gcode_delays.rs"]
mod gcode_processor_end_gcode_delays;
#[path = "gcode_streaming_sink.rs"]
mod gcode_streaming_sink;
#[path = "gcode_thumbnail_image_free.rs"]
mod gcode_thumbnail_image_free;
#[path = "gcode_thumbnail_images.rs"]
mod gcode_thumbnail_images;
#[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
#[path = "gcode_thumbnail_render.rs"]
mod gcode_thumbnail_render;
#[path = "installed_printers.rs"]
mod installed_printers;
#[path = "instance_bounds_cache.rs"]
mod instance_bounds_cache;
#[path = "k2_legacy_alias.rs"]
mod k2_legacy_alias;
#[path = "lay_on_face.rs"]
mod lay_on_face;
#[path = "layer_height_allowed.rs"]
mod layer_height_allowed;
#[path = "layer_height_brush.rs"]
mod layer_height_brush;
#[path = "layer_height_reset.rs"]
mod layer_height_reset;
#[path = "layer_height_texture.rs"]
mod layer_height_texture;
#[path = "legacy_export_guard.rs"]
mod legacy_export_guard;
#[path = "mesh_3mf_elements.rs"]
mod mesh_3mf_elements;
#[path = "multi_plate_instances_keep_global_coordinates.rs"]
mod multi_plate_instances_keep_global_coordinates;
#[path = "multipart_stl_import.rs"]
mod multipart_stl_import;
#[path = "nonfinite_latch_is_per_emission.rs"]
mod nonfinite_latch_is_per_emission;
#[path = "opened_damaged_filament_index.rs"]
mod opened_damaged_filament_index;
#[path = "opened_project_presets.rs"]
mod opened_project_presets;
#[path = "parallel_slicing.rs"]
mod parallel_slicing;
#[path = "placement_scene.rs"]
mod placement_scene;
#[path = "planar_cut_snap_mesh.rs"]
mod planar_cut_snap_mesh;
#[path = "plate_spiral_vase.rs"]
mod plate_spiral_vase;
#[path = "plate_spiral_vase_load.rs"]
mod plate_spiral_vase_load;
#[path = "plateless_instances_hit_no_suitable_objects_gate.rs"]
mod plateless_instances_hit_no_suitable_objects_gate;
#[path = "plater_assemble.rs"]
mod plater_assemble;
#[path = "plater_copy_paste.rs"]
mod plater_copy_paste;
#[path = "plater_erased_overrides.rs"]
mod plater_erased_overrides;
#[path = "plater_filament_device_vectors.rs"]
mod plater_filament_device_vectors;
#[path = "plater_filament_slot_colour.rs"]
mod plater_filament_slot_colour;
#[path = "plater_flush_recalculation.rs"]
mod plater_flush_recalculation;
#[path = "plater_flushing_volumes.rs"]
mod plater_flushing_volumes;
#[path = "plater_inline_filament.rs"]
mod plater_inline_filament;
#[path = "plater_nozzle_count_bounds.rs"]
mod plater_nozzle_count_bounds;
#[path = "plater_physical_filament_slots.rs"]
mod plater_physical_filament_slots;
#[path = "plater_plate_custom_gcodes.rs"]
mod plater_plate_custom_gcodes;
#[path = "plater_plate_filament_edits.rs"]
mod plater_plate_filament_edits;
#[path = "plater_plate_sync_and_lock_save.rs"]
mod plater_plate_sync_and_lock_save;
#[path = "plater_section_caps.rs"]
mod plater_section_caps;
#[path = "plater_selected_filament_slots.rs"]
mod plater_selected_filament_slots;
#[path = "plater_selected_preset_slot_edits.rs"]
mod plater_selected_preset_slot_edits;
#[path = "plater_selection_flush_recalculation.rs"]
mod plater_selection_flush_recalculation;
#[path = "plater_transform_numeric_bounds.rs"]
mod plater_transform_numeric_bounds;
#[path = "plugin_contouring.rs"]
mod plugin_contouring;
#[path = "plugin_curl_estimation.rs"]
mod plugin_curl_estimation;
#[path = "plugin_edit_boundaries.rs"]
mod plugin_edit_boundaries;
#[path = "plugin_gcode_post_process.rs"]
mod plugin_gcode_post_process;
#[path = "plugin_infill.rs"]
mod plugin_infill;
#[path = "plugin_ironing.rs"]
mod plugin_ironing;
#[path = "plugin_observation.rs"]
mod plugin_observation;
#[path = "plugin_options.rs"]
mod plugin_options;
#[path = "plugin_overhangs_for_lift.rs"]
mod plugin_overhangs_for_lift;
#[path = "plugin_perimeters.rs"]
mod plugin_perimeters;
#[path = "plugin_perimeters_runtime.rs"]
mod plugin_perimeters_runtime;
#[path = "plugin_prepare_infill.rs"]
mod plugin_prepare_infill;
#[path = "plugin_simplify_path.rs"]
mod plugin_simplify_path;
#[path = "plugin_skirt_brim.rs"]
mod plugin_skirt_brim;
#[path = "plugin_support_material.rs"]
mod plugin_support_material;
#[path = "plugin_unattached.rs"]
mod plugin_unattached;
#[path = "plugin_wipe_tower.rs"]
mod plugin_wipe_tower;
#[path = "post_process_rejection.rs"]
mod post_process_rejection;
#[path = "preset_catalog_defaults.rs"]
mod preset_catalog_defaults;
#[path = "preset_catalog_handle.rs"]
mod preset_catalog_handle;
#[path = "preset_catalog_printers.rs"]
mod preset_catalog_printers;
#[path = "user_presets_for_printer.rs"]
mod user_presets_for_printer;

#[path = "opened_presets.rs"]
mod opened_presets;

#[path = "selection_catalog.rs"]
mod selection_catalog;

#[path = "preset_delete_replacement.rs"]
mod preset_delete_replacement;
#[path = "preset_editor_corrections.rs"]
mod preset_editor_corrections;

#[path = "preset_edits.rs"]
mod preset_edits;
#[path = "preset_source_admission.rs"]
mod preset_source_admission;
#[path = "preset_transfer.rs"]
mod preset_transfer;
#[path = "printer_models.rs"]
mod printer_models;
#[path = "process_float_wire.rs"]
mod process_float_wire;
#[path = "process_preset_editor.rs"]
mod process_preset_editor;
#[path = "processed_filament_config.rs"]
mod processed_filament_config;
#[path = "processor_legend_totals.rs"]
mod processor_legend_totals;
#[path = "profile_bundle_compat.rs"]
mod profile_bundle_compat;
#[path = "profile_entry_overrides.rs"]
mod profile_entry_overrides;
#[path = "profile_entry_processed.rs"]
mod profile_entry_processed;
#[path = "profile_filament_self_index.rs"]
mod profile_filament_self_index;
#[path = "profile_json_bom.rs"]
mod profile_json_bom;
#[path = "profile_public_api.rs"]
mod profile_public_api;
#[path = "profile_settings.rs"]
mod profile_settings;
#[path = "project_preset_save.rs"]
mod project_preset_save;
#[path = "prusa_3mf_import.rs"]
mod prusa_3mf_import;
#[path = "qhull_qt_facet_repair.rs"]
mod qhull_qt_facet_repair;
#[path = "simplify_keep_painting.rs"]
mod simplify_keep_painting;
#[path = "simplify_model.rs"]
mod simplify_model;
#[path = "simplify_painting_support.rs"]
pub(crate) mod simplify_painting_support;
#[path = "simplify_shared_mesh.rs"]
mod simplify_shared_mesh;
#[path = "slice_bed_type_default.rs"]
mod slice_bed_type_default;
#[path = "slice_bed_type_initialization.rs"]
mod slice_bed_type_initialization;
#[path = "template_errors_surface_upstream_format.rs"]
mod template_errors_surface_upstream_format;
#[path = "three_mf_import.rs"]
mod three_mf_import;
#[path = "vendor_nameless_include.rs"]
mod vendor_nameless_include;
#[path = "vendor_variant_chain.rs"]
mod vendor_variant_chain;
#[path = "version_identity.rs"]
mod version_identity;

#[path = "plater_assemble_bounds.rs"]
mod plater_assemble_bounds;
#[path = "plater_unique_ids.rs"]
mod plater_unique_ids;

#[path = "plater_drop.rs"]
mod plater_drop;

#[path = "plater_center_ground.rs"]
mod plater_center_ground;

#[path = "plater_split_nonmodel.rs"]
mod plater_split_nonmodel;

#[path = "plater_split_auto_drop.rs"]
mod plater_split_auto_drop;

#[path = "plater_split_flat.rs"]
mod plater_split_flat;
#[path = "plater_split_new_objects.rs"]
mod plater_split_new_objects;

#[path = "nlohmann_json_stream.rs"]
mod nlohmann_json_stream;

#[path = "assembly_view_writers.rs"]
mod assembly_view_writers;
#[path = "live_validation.rs"]
mod live_validation;
#[path = "placement_validation.rs"]
mod placement_validation;
#[path = "plate_notices.rs"]
mod plate_notices;
#[path = "print_volume_object_state.rs"]
mod print_volume_object_state;
#[path = "zip_archive_reader.rs"]
mod zip_archive_reader;

#[path = "opened_library_exclusions.rs"]
mod opened_library_exclusions;

#[path = "opened_project_embedded_preset.rs"]
mod opened_project_embedded_preset;

#[path = "mesh_boolean.rs"]
mod mesh_boolean;
#[path = "mesh_boolean_list.rs"]
mod mesh_boolean_list;
#[path = "mesh_boolean_mirror.rs"]
mod mesh_boolean_mirror;
#[path = "opened_mixed_filament_growth.rs"]
mod opened_mixed_filament_growth;

#[path = "preset_create.rs"]
mod preset_create;

#[path = "plater_delete_volumes.rs"]
mod plater_delete_volumes;
#[path = "preset_create_printer.rs"]
mod preset_create_printer;

#[path = "plater_separate_instances.rs"]
mod plater_separate_instances;
