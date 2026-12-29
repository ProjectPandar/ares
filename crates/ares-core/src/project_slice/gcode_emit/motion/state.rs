mod config;
mod layer;
pub(in crate::project_slice::gcode_emit) use layer::{LayerBegin, begin_layer};
mod object_labels;
mod placeholders;
pub(in crate::project_slice::gcode_emit) use object_labels::*;
mod travel;
pub(in crate::project_slice::gcode_emit) use travel::begin_path_travel;

use std::collections::BTreeMap;

use super::{MotionOptions, arc, extruder_state};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(in crate::project_slice::gcode_emit) enum LiftMode {
    #[default]
    Normal,
    Slope,
    Spiral,
}

/// Deferred lazy lift (`GCodeWriter::m_to_lift_type` and `m_to_lift`,
/// `GCodeWriter.cpp:927-928`), capturing the scheduled distance from the
/// outgoing extruder before any subsequent toolchange updates `options.z_hop`.
#[derive(Clone, Copy, Debug)]
pub(in crate::project_slice::gcode_emit) struct PendingLift {
    pub(in crate::project_slice::gcode_emit) mode: LiftMode,
    pub(in crate::project_slice::gcode_emit) amount: f64,
}

use super::shared_reversals::SharedEntityReversals;

#[derive(Default)]
pub(in crate::project_slice::gcode_emit) struct PathScratch {
    pub(in crate::project_slice::gcode_emit::motion) scaled_points: Vec<(i64, i64)>,
    pub(in crate::project_slice::gcode_emit::motion) local_points: Vec<(f64, f64)>,
    pub(in crate::project_slice::gcode_emit::motion) points: Vec<(f64, f64)>,
    pub(in crate::project_slice::gcode_emit::motion) arc_points: Vec<arc::Point>,
    pub(in crate::project_slice::gcode_emit::motion) segments: Vec<arc::Segment>,
    pub(in crate::project_slice::gcode_emit::motion) loop_wipe: Vec<arc::Point>,
    pub(in crate::project_slice::gcode_emit::motion) travel_points: Vec<crate::geometry::Point>,
    pub(in crate::project_slice::gcode_emit::motion) region_entities:
        Vec<super::layer::RegionEntities>,
    pub(in crate::project_slice::gcode_emit::motion) overhang: super::overhang::OverhangScratch,
    pub(in crate::project_slice::gcode_emit) containment_cache: super::path::ContainmentCache,
}

#[derive(Clone)]
pub(in crate::project_slice::gcode_emit) struct OriginBoundary {
    pub(in crate::project_slice::gcode_emit) slices: std::rc::Rc<[crate::geometry::ExPolygon]>,
    pub(in crate::project_slice::gcode_emit) chunk_spacing: f32,
    pub(in crate::project_slice::gcode_emit) router_spacing: f32,
    pub(in crate::project_slice::gcode_emit) scale: crate::geometry::CoordinateScale,
}

impl Default for OriginBoundary {
    fn default() -> Self {
        Self {
            slices: std::rc::Rc::from([]),
            chunk_spacing: 0.0,
            router_spacing: 0.0,
            scale: crate::geometry::CoordinateScale::Normal,
        }
    }
}

#[derive(Default)]
pub(in crate::project_slice::gcode_emit) struct EmitState {
    pub(in crate::project_slice::gcode_emit) path_scratch: PathScratch,
    pub(in crate::project_slice::gcode_emit) belt: Option<super::BeltWriter>,
    pub(in crate::project_slice::gcode_emit) belt_bands: Option<super::BeltBands>,
    pub(in crate::project_slice::gcode_emit) belt_piece: Option<(bool, usize)>,
    pub(in crate::project_slice::gcode_emit) belt_travel_width: f64,
    pub(in crate::project_slice::gcode_emit) belt_travel_is_brim: bool,
    pub(in crate::project_slice::gcode_emit) belt_apron: bool,
    pub(in crate::project_slice::gcode_emit) belt_brim_emit: bool,
    pub(in crate::project_slice::gcode_emit) belt_fan_layers: usize,
    pub(in crate::project_slice::gcode_emit) belt_in_fan_band: bool,
    pub(in crate::project_slice::gcode_emit) emitted_brim_instances:
        std::collections::BTreeSet<(usize, usize)>,
    pub(in crate::project_slice::gcode_emit) contour_z_too_low: bool,
    pub(in crate::project_slice::gcode_emit) last_path_z_contoured: bool,
    pub(in crate::project_slice::gcode_emit) total_layer_count: usize,
    pub(in crate::project_slice::gcode_emit) template_rng: super::super::value::TemplateRng,
    pub(in crate::project_slice::gcode_emit) template_context:
        super::super::template::ExportContext,
    pub(in crate::project_slice::gcode_emit) writer_temperatures:
        super::super::machine::WriterTemperatures,
    pub(in crate::project_slice::gcode_emit) hold_chamber_temp_for_flat_print: bool,
    pub(in crate::project_slice::gcode_emit) first_layer_hull_placeholder:
        std::sync::Arc<std::collections::HashMap<String, super::super::value::Value>>,
    pub(in crate::project_slice::gcode_emit) variant_placeholders:
        Option<super::super::placeholders::VariantPlaceholders>,
    pub(in crate::project_slice::gcode_emit) in_head_wrap_detect_zone: bool,
    pub(in crate::project_slice::gcode_emit) first_layer_center: Option<[f64; 2]>,
    pub(in crate::project_slice::gcode_emit) bed_printable_area: Option<crate::geometry::Polygon>,
    pub(in crate::project_slice::gcode_emit) exclusion_volumes: Option<super::exclusion::Volumes>,
    pub(in crate::project_slice::gcode_emit) pending_start_position:
        Option<super::exclusion::StartupPosition>,
    pub(in crate::project_slice::gcode_emit) extruder_printable_areas:
        Vec<crate::geometry::Polygon>,
    pub(in crate::project_slice::gcode_emit) wipe_tower:
        Option<super::super::wipe_tower::Integration>,
    pub(in crate::project_slice::gcode_emit) adaptive_pa_flow: Option<f64>,
    pub(in crate::project_slice::gcode_emit) adaptive_pa_emitted: bool,
    pub(in crate::project_slice::gcode_emit) adaptive_pa_last_flow: f64,
    pub(in crate::project_slice::gcode_emit) adaptive_pa_resets: Vec<(usize, f64)>,
    pub(in crate::project_slice::gcode_emit) adaptive_pa_layer: usize,
    pub(in crate::project_slice::gcode_emit) power_loss_recovery:
        crate::gcode_power_loss_recovery::PowerLossRecoveryState,
    pub(in crate::project_slice::gcode_emit) x: f64,
    pub(in crate::project_slice::gcode_emit) y: f64,
    pub(in crate::project_slice::gcode_emit) extruder: extruder_state::ExtruderState,
    pub(in crate::project_slice::gcode_emit) extruders: super::ExtruderRegistry,
    pub(in crate::project_slice::gcode_emit) initial_filaments:
        crate::project_slice::gcode_emit::machine::first_filaments::InitialFilaments,
    pub(in crate::project_slice::gcode_emit) layered_group:
        Option<super::super::tool_ordering::layered_group::LayeredNozzleGroupResult>,
    pub(in crate::project_slice::gcode_emit) installed_layer_heads: Option<i32>,
    pub(in crate::project_slice::gcode_emit) offset: (f64, f64),
    /// `GCode::point_to_gcode` (`GCode.cpp:8124-8127`) evaluates
    /// `unscale(point) + m_origin - extruder_offset` strictly left-to-right;
    /// folding the extruder offset into `offset` first rounds one ULP
    /// differently across 0.0005 formatting boundaries (mHlqqz X149.029).
    pub(in crate::project_slice::gcode_emit) origin: (f64, f64),
    /// Writer offset from `GCode.hpp:270–274`: plate origin plus the optional
    /// IMEX zone shift. Machine-space `x` and `y` subtract it at emission.
    pub(in crate::project_slice::gcode_emit) xy_offset: (f64, f64),
    pub(in crate::project_slice::gcode_emit) extruder_offset: (f64, f64),
    /// `m_curr_extruder_id != -1` (`GCode.cpp:8138-8144`): the extruder
    /// offset only applies to `gcode_to_point` write-backs once the
    /// initial `set_extruder` ran. BBL's `init_extruder` precedes its
    /// filament-start (`GCode.cpp:3144`); the non-BBL extruder is
    /// selected inside `set_extruder` AFTER rendering filament-start
    /// (`GCode.cpp:7736-7746`).
    pub(in crate::project_slice::gcode_emit) extruder_selected: bool,
    /// BBL `init_extruder` (`GCode.cpp:4418`) selected the non-support
    /// filament but left the persistent seeded `current_extruder`
    /// untouched; the seed is published at the end of the first
    /// `set_extruder` (`GCode.cpp:11408`), including the re-selection
    /// of the initial filament. While this is set, the change-render
    /// config keeps `current_extruder` at the initial filament
    /// instead of the writer's active filament.
    pub(in crate::project_slice::gcode_emit) bbl_init_pending: bool,
    pub(in crate::project_slice::gcode_emit) current_hotend: i32,
    pub(in crate::project_slice::gcode_emit) current_nozzle_id: i64,
    pub(in crate::project_slice::gcode_emit) toolchange_count: usize,
    pub(in crate::project_slice::gcode_emit) start_gcode_filament: Option<usize>,
    pub(in crate::project_slice::gcode_emit) start_gcode_sets_nozzle_temperature: bool,
    pub(in crate::project_slice::gcode_emit) scale_factor: f64,
    pub(in crate::project_slice::gcode_emit) travel_feedrate: f64,
    pub(in crate::project_slice::gcode_emit) extrusion_feedrate: f64,
    pub(in crate::project_slice::gcode_emit) current_feedrate: f64,
    pub(in crate::project_slice::gcode_emit) feedrate: super::format::FeedrateFormatter,
    pub(in crate::project_slice::gcode_emit) options: MotionOptions,
    /// Layer-start `auto_lift_type` from the outgoing filament (`GCode.cpp:6727`).
    pub(in crate::project_slice::gcode_emit) layer_lift_mode: LiftMode,
    /// Outgoing lift type captured before a Type1 tool switch (`GCode.cpp:1209`).
    pub(in crate::project_slice::gcode_emit) outgoing_lift_mode: Option<LiftMode>,
    pub(in crate::project_slice::gcode_emit) force_standard_precision: bool,
    /// Current region field in GCode::m_config; object applies do not reset it.
    pub(in crate::project_slice::gcode_emit) current_seam_gap: crate::FloatOrPercent,
    /// Source object index of the last object config applied to `m_config`.
    pub(in crate::project_slice::gcode_emit) motion_object: Option<usize>,
    /// Resolved region last applied to `m_config`, as `(print object, region)`.
    pub(in crate::project_slice::gcode_emit) active_region: Option<(usize, usize)>,
    /// Current object field in GCode::m_config, applied before each instance's body.
    pub(in crate::project_slice::gcode_emit) current_brim_flow_ratio: f64,
    pub(in crate::project_slice::gcode_emit) current_support_speed:
        crate::options::OrcaFloatsNullable,
    pub(in crate::project_slice::gcode_emit) auto_lift: super::auto_lift::AutoLift,
    pub(in crate::project_slice::gcode_emit) active_layer_print_z: f64,
    pub(in crate::project_slice::gcode_emit) small_area_flow:
        crate::extrusions::SmallAreaInfillFlowCompensation,
    /// Object-level shared orientation state for chained emission: the port
    /// of upstream's in-place reversals of the SHARED layer entities
    /// (`GCode.cpp:6164,6201` over the pointer vector; `ShortestPath.cpp:
    /// 1040-1052` `out.back()->reverse()`), which later islands/instances
    /// of the same source object observe. Keyed by
    /// `(source_object_index, layer)` — never cross-layer, never
    /// cross-object; deterministic and independent of parallelism.
    pub(in crate::project_slice::gcode_emit) shared_reversals: SharedEntityReversals,
    /// Cached `shares_print_toolpaths` representatives per source object
    /// (`Print.cpp:2240-2251`) — the object whose shared layers later
    /// identical objects observe.
    pub(in crate::project_slice::gcode_emit) print_sharing:
        std::collections::BTreeMap<(usize, usize), (usize, usize)>,
    pub(in crate::project_slice::gcode_emit) small_area_gate: super::super::small_area::Gate,
    /// Active layer id — upstream's `layer->id()`
    /// (`GCode.cpp:5689`, `GCode.hpp:671-676`): raft layers occupy ids
    /// `0..raft_count`, so the first object layer after a raft has id
    /// `raft_count`, not 0. First-layer speed/accel/jerk gates read this
    /// via `on_first_layer` (`id()==0 && bottom_z≈0`) and the over-raft
    /// flag below.
    pub(in crate::project_slice::gcode_emit) layer_index: usize,
    pub(in crate::project_slice::gcode_emit) current_object_idx: usize,
    /// Current `m_layer`'s `id()==0 && abs(bottom_z)<EPSILON`, distinct
    /// from the global layer counter (`GCode.hpp:670`).
    pub(in crate::project_slice::gcode_emit) on_first_layer: bool,
    /// `GCode::m_cur_layer_idx` (`GCode.cpp:6188,6633`): the active layer's id.
    pub(in crate::project_slice::gcode_emit) config_layer: usize,
    /// `GCodeWriter::m_cached_extruder_idx` (`GCodeWriter.cpp:810,1674`).
    pub(in crate::project_slice::gcode_emit) travel_head: usize,
    /// `GCodeWriter::m_is_first_layer` (`GCode.cpp:6649`).
    pub(in crate::project_slice::gcode_emit) writer_first_layer: bool,
    /// Global merged chunk counter (`GCode::m_layer_index`).
    pub(in crate::project_slice::gcode_emit) layer_chunk_index: usize,
    /// `m_object_layer_over_raft` (`GCode.cpp:5339-5344`): the first
    /// object layer printed over a raft interface — applies
    /// `initial_layer_speed`/`initial_layer_infill_speed` to non-bottom
    /// roles (`GCode.cpp:6564-6570`).
    pub(in crate::project_slice::gcode_emit) object_layer_over_raft: bool,
    pub(in crate::project_slice::gcode_emit) spiral_vase: bool,
    pub(in crate::project_slice::gcode_emit) spiral_vase_layer: bool,
    pub(in crate::project_slice::gcode_emit) positioned: bool,
    /// The Z the machine start/filament g-code left the nozzle at; mirrors
    /// `GCodeWriter::m_pos(2)` for the `change_layer` `will_move_z` gate.
    pub(in crate::project_slice::gcode_emit) writer_z: Option<f64>,
    /// `GCode.hpp:607-608`: numeric cursor defaults to zero independently of
    /// its defined flag; writer-only inward moves change neither field.
    pub(in crate::project_slice::gcode_emit) last_scaled_position: (i64, i64),
    pub(in crate::project_slice::gcode_emit) last_position_defined: bool,
    pub(in crate::project_slice::gcode_emit) last_feature: Option<&'static str>,
    /// `m_last_notgapfill_extrusion_role` (`GCode.cpp:7255-7257`): the last
    /// emitted feature that is not gap fill — the `retract_lift_enforce`
    /// top-surface check (`GCode.cpp:7682`) reads this, not `last_feature`.
    pub(in crate::project_slice::gcode_emit) last_notgapfill_feature: Option<&'static str>,
    /// `;_EXTRUSION_ROLE:n` emission gate (`m_enable_extrusion_role_markers`,
    /// `GCode.cpp:2544` — on when the PressureEqualizer is in the pipeline).
    pub(in crate::project_slice::gcode_emit) extrusion_role_markers: bool,
    pub(in crate::project_slice::gcode_emit) last_extrusion_role: Option<u32>,
    /// Frozen `base_config` for the role-change templates
    /// (`GCode.cpp:6752-6758` merges DynamicConfig over the global
    /// placeholder parser config).
    pub(in crate::project_slice::gcode_emit) role_change_config:
        Option<crate::project_slice::gcode_emit::value::Config>,
    pub(in crate::project_slice::gcode_emit) last_width: Option<f32>,
    pub(in crate::project_slice::gcode_emit) last_height: Option<f32>,
    pub(in crate::project_slice::gcode_emit) last_acceleration: Option<u32>,
    pub(in crate::project_slice::gcode_emit) last_jerk: Option<f64>,
    pub(in crate::project_slice::gcode_emit) layer_z: f64,
    pub(in crate::project_slice::gcode_emit) mixed_sublayer:
        Option<super::super::tool_ordering::mixed::Sublayer>,
    pub(in crate::project_slice::gcode_emit) type2_entry_z: f64,
    /// `m_max_layer_z` (`GCode.cpp:4630`): running float-domain max of the
    /// RAW print z (no `z_offset`), feeding the `{max_layer_z}` wrapping
    /// template — upstream supplies the float-rounded value
    /// (`GCode.cpp:5221`).
    pub(in crate::project_slice::gcode_emit) max_layer_z: f32,
    pub(in crate::project_slice::gcode_emit) last_layer_accumulated_mass: f64,
    pub(in crate::project_slice::gcode_emit) source_layer_z: f64,
    pub(in crate::project_slice::gcode_emit) wipe_path: Vec<arc::Point>,
    pub(in crate::project_slice::gcode_emit) wipe_start: Option<arc::Point>,
    pub(in crate::project_slice::gcode_emit) lifted: bool,
    /// Upstream `m_lifted` as a DISTANCE (`GCodeWriter.cpp:770-830`):
    /// reduced by in-band z deltas, cleared on real z moves — the bool
    /// above cannot represent partial reduction.
    pub(in crate::project_slice::gcode_emit) lifted_amount: f64,
    pub(in crate::project_slice::gcode_emit) template_lifted: bool,
    pub(in crate::project_slice::gcode_emit) pending_lift: Option<PendingLift>,
    pub(in crate::project_slice::gcode_emit) part_fan_speed: u8,
    pub(in crate::project_slice::gcode_emit) physical_fan_speed: u8,
    pub(in crate::project_slice::gcode_emit) overhang_fan_active: bool,
    pub(in crate::project_slice::gcode_emit) overhang_fan_marker_layer: Option<usize>,
    pub(in crate::project_slice::gcode_emit) internal_bridge_fan_active: bool,
    pub(in crate::project_slice::gcode_emit) internal_bridge_fan_marker_layer: Option<usize>,
    pub(in crate::project_slice::gcode_emit) support_interface_fan_marker_layer: Option<usize>,
    pub(in crate::project_slice::gcode_emit) ironing_fan_marker_layer: Option<usize>,
    pub(in crate::project_slice::gcode_emit) pending_object_start: Option<(u32, [u8; 12])>,
    pub(in crate::project_slice::gcode_emit) filament_instances_code: Option<[u8; 12]>,
    pub(in crate::project_slice::gcode_emit) layer_object_labels:
        Option<super::super::object::LayerLabels>,
    pub(in crate::project_slice::gcode_emit) last_travel_acceleration: Option<u32>,
    pub(in crate::project_slice::gcode_emit) pending_exclude_start: Option<String>,
    pub(in crate::project_slice::gcode_emit) pending_exclude_end: Option<String>,
    pub(in crate::project_slice::gcode_emit) pending_object_stop_label: Option<u32>,
    pub(in crate::project_slice::gcode_emit) tags: super::super::tags::Tags,
    /// The one-shot routing disable armed at the END of the first-layer
    // skirt emission (`disable_once`, `GCode.cpp:4448-4450`) and of the
    // brim emission (`GCode.cpp:4498-4500`): a straight travel to the
    // first object point. Consumed right after the first planning slot
    // (`reset_once_modifiers`, `GCode.cpp:7429-7431`).
    pub(in crate::project_slice::gcode_emit) avoid_crossing_disabled_once: bool,
    /// `use_external_mp_once` (`AvoidCrossingPerimeters.hpp:21`): armed
    /// when a new object copy starts (`GCode.cpp:5380-5384`), the first
    /// travel routes along the chunk-wide hole boundary; cleared with the
    /// other once-modifiers right after the first planning slot
    /// (`GCode.cpp:7429-7431`) and re-armed around the post-wipe re-plan
    /// (`GCode.cpp:7446-7451`).
    pub(in crate::project_slice::gcode_emit) use_external_mp_once: bool,
    pub(in crate::project_slice::gcode_emit) origin_boundary: Option<OriginBoundary>,
    /// `use_external_mp` (`AvoidCrossingPerimeters.hpp:19`): the
    /// skirt/brim emission windows plan every travel against the external
    /// boundary (`GCode.cpp:4413/:4448`, `:4496/:4498`).
    pub(in crate::project_slice::gcode_emit) use_external_mp: bool,
    pub(in crate::project_slice::gcode_emit) pending_layer_retract: bool,
    pub(in crate::project_slice::gcode_emit) layer_change_travel_pending: bool,
    /// A layer joined to the prime tower layer below (`GCode.hpp:145-147`,
    /// v2.5.5 135f383e; set by the layer schedule).
    pub(in crate::project_slice::gcode_emit) layer_joined: bool,
    pub(in crate::project_slice::gcode_emit) traditional_timelapse: bool,
    pub(in crate::project_slice::gcode_emit) traditional_timelapse_unsupported: bool,
    pub(in crate::project_slice::gcode_emit) timelapse_picker:
        super::super::timelapse_pos::PickerCache,
    /// Current sequential object (`GCode.cpp:4701`) and the preceding
    /// `m_printed_objects` history pushed at `:4714`.
    pub(in crate::project_slice::gcode_emit) current_object: Option<usize>,
    pub(in crate::project_slice::gcode_emit) printed_objects: Vec<usize>,
    pub(in crate::project_slice::gcode_emit) farthest_point:
        super::super::layers::farthest::Context,
    /// `process_layer` local (`GCode.cpp:4653`), reset each layer.
    pub(in crate::project_slice::gcode_emit) has_insert_timelapse_gcode: bool,
    /// Whether this layer chunk already emitted its layer-end tail (`GCode.cpp:5527-5546`).
    pub(in crate::project_slice::gcode_emit) layer_end_emitted: bool,
    /// `ToolOrdering::most_used_extruder` (`ToolOrdering.cpp:955-981`).
    pub(in crate::project_slice::gcode_emit) most_used_extruder: usize,
    /// Per-layer avoid-crossing routing boundary, dropped by `begin_layer`.
    pub(in crate::project_slice::gcode_emit) avoid_boundary:
        Option<std::rc::Rc<super::path::Boundary>>,
    /// `ppi.failed_templates` (`GCode.cpp:3920-3933`): first failure per template name.
    pub(in crate::project_slice::gcode_emit) failed_templates: BTreeMap<String, String>,
    /// The check before a layer (`GCode.cpp:5181,5278`) found a failed template.
    pub(in crate::project_slice::gcode_emit) stopped_by_template: bool,
}

impl EmitState {
    pub(in crate::project_slice::gcode_emit) fn reset_layer_timelapse(&mut self) {
        self.has_insert_timelapse_gcode = false;
        self.layer_end_emitted = false;
    }

    pub(in crate::project_slice::gcode_emit) fn record_template_failure(
        &mut self,
        name: &str,
        error: &str,
    ) {
        if !self.stopped_by_template {
            self.failed_templates
                .entry(name.to_owned())
                .or_insert_with(|| error.to_owned());
        }
    }

    pub(in crate::project_slice::gcode_emit) fn stop_on_template_failure(&mut self) -> bool {
        self.stopped_by_template = !self.failed_templates.is_empty();
        self.stopped_by_template
    }

    /// Track an emitted Z coordinate (`GCodeWriter::m_pos(2)`).
    pub(in crate::project_slice::gcode_emit) fn record_z(&mut self, z: f64) {
        self.writer_z = Some(z);
    }

    /// `GCodeWriter::get_xy_offset` (`GCodeWriter.hpp:135`) narrows to `Vec2f`.
    pub(in crate::project_slice::gcode_emit) fn xy_offset_f32(&self) -> [f32; 2] {
        [self.xy_offset.0 as f32, self.xy_offset.1 as f32]
    }
}

#[derive(Clone, Copy)]
pub(in crate::project_slice::gcode_emit) struct LayerGeometry<'a> {
    pub(in crate::project_slice::gcode_emit) timelapse_context:
        super::super::timelapse::Context<'a>,
    /// Per-layer nearest-seam penalty data for the Nearest mode — the
    /// layer's candidates with emit-time gaussian distance selection
    /// (`SeamPlacer.cpp:1500-1560`).
    pub(in crate::project_slice::gcode_emit) nearest_seam_penalties:
        Option<&'a crate::project_slice::island_print_order::NearestSeamLayer>,
    /// `staggered_inner_seams` from the owning object (`SeamPlacer.cpp:1601`).
    pub(in crate::project_slice::gcode_emit) staggered_inner: bool,
    pub(in crate::project_slice::gcode_emit) internal_surfaces:
        &'a [&'a crate::project_slice::region_slices::RegionSurface],
    /// Active SupportLayer containment, independent of pair-selected planner geometry.
    pub(in crate::project_slice::gcode_emit) support_islands:
        Option<super::support::LayerAreas<'a>>,
    pub(in crate::project_slice::gcode_emit) scale: crate::geometry::CoordinateScale,
    /// The previous layer's curled lines — upstream `Layer::curled_lines`
    /// pre-estimated by `curl_estimation` and consumed one layer later
    /// (`ExtrusionProcessor.hpp:296-308` `prepare_for_new_layer`).
    pub(in crate::project_slice::gcode_emit) previous_curled: &'a [super::CurledLine],
    pub(in crate::project_slice::gcode_emit) previous_layer_boundary:
        Option<&'a super::LowerBoundaryIndex>,
    /// Current layer's merged slices plus the perimeter spacing and top
    /// surfaces — the avoid-crossing boundary inputs
    /// (`AvoidCrossingPerimeters.cpp:1099-1134`).
    pub(in crate::project_slice::gcode_emit) avoid_crossing: AvoidCrossingGeometry<'a>,
}

#[derive(Clone, Copy)]
pub(in crate::project_slice::gcode_emit) struct AvoidCrossingGeometry<'a> {
    pub(in crate::project_slice::gcode_emit) layer_slices: &'a [crate::geometry::ExPolygon],
    pub(in crate::project_slice::gcode_emit) perimeter_spacing: f32,
    pub(in crate::project_slice::gcode_emit) external_perimeter_width: f32,
    pub(in crate::project_slice::gcode_emit) top_surfaces: &'a [&'a crate::geometry::ExPolygon],
    /// Every print object's slices at this print z and the cross-object
    /// average perimeter spacing, feeding the EXTERNAL motion planner's
    /// hole boundary (`get_boundary_external`,
    /// `AvoidCrossingPerimeters.cpp:1137-1189`). Already translated once
    /// per print instance (`:1172-1177`), i.e. plate coordinates —
    /// `layers/group.rs` `boundary_slices`.
    pub(in crate::project_slice::gcode_emit) chunk_slices: &'a [crate::geometry::ExPolygon],
    pub(in crate::project_slice::gcode_emit) chunk_perimeter_spacing: f32,
}
