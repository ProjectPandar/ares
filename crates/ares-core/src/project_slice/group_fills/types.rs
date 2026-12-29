use crate::{
    ExtrusionRole, ProcessInfillPattern,
    geometry::ExPolygon,
    project_slice::{perimeters::types::Flow, region_slices::RegionSurfaceKind},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::project_slice) enum SurfaceFillPattern {
    Configured(ProcessInfillPattern),
    ConcentricInternal,
}

#[derive(Clone, Copy, Debug)]
pub(in crate::project_slice) struct SurfaceFillParams {
    pub(in crate::project_slice) extruder: u32,
    pub(in crate::project_slice) pattern: SurfaceFillPattern,
    pub(in crate::project_slice) fill_order: crate::ProcessSurfaceFillOrder,
    /// `FillBase.cpp:197-198`: top-solid-infill calibration uses a fixed order.
    pub(in crate::project_slice) flowrate_special_order: bool,
    pub(in crate::project_slice) center_of_surface_pattern: crate::ProcessCenterOfSurfacePattern,
    pub(in crate::project_slice) separated_infills: bool,
    pub(in crate::project_slice) spacing: f64,
    pub(in crate::project_slice) overlap: f64,
    pub(in crate::project_slice) angle: f32,
    pub(in crate::project_slice) fixed_angle: bool,
    pub(in crate::project_slice) bridge: bool,
    pub(in crate::project_slice) bridge_angle: f32,
    pub(in crate::project_slice) density: f32,
    pub(in crate::project_slice) multiline: i32,
    pub(in crate::project_slice) adaptive_line_spacing: f64,
    pub(in crate::project_slice) anchor_length: f32,
    pub(in crate::project_slice) anchor_length_max: f32,
    pub(in crate::project_slice) flow: Flow,
    pub(in crate::project_slice) extrusion_role: ExtrusionRole,
    pub(in crate::project_slice) loop_clipping: i64,
    pub(in crate::project_slice) role_speed: f32,
    pub(in crate::project_slice) role_flow_ratio: f64,
    pub(in crate::project_slice) lateral_lattice_angle_1: f32,
    pub(in crate::project_slice) lateral_lattice_angle_2: f32,
    pub(in crate::project_slice) infill_lock_depth: f32,
    pub(in crate::project_slice) skin_infill_depth: f32,
    pub(in crate::project_slice) symmetric_infill_y_axis: bool,
    /// `params.horiz_move` (`FillBase.hpp:103`) — the crosszag/lockedzag
    /// horizontal shift `±scale_(infill_shift_step) * (layer_id/2)`
    /// (`Fill.cpp:1312-1315`).
    pub(in crate::project_slice) horiz_move: f32,
    pub(in crate::project_slice) infill_overhang_angle: f32,
    pub(in crate::project_slice) gyroid_optimized: bool,
    pub(in crate::project_slice) adaptive_infill_mode: crate::ProcessAdaptiveInfillMode,
    pub(in crate::project_slice) adaptive_infill_interior_density: f32,
    pub(in crate::project_slice) adaptive_infill_gradient: crate::ProcessAdaptiveInfillGradient,
    pub(in crate::project_slice) infill_complete_top: bool,
    pub(in crate::project_slice) smooth_factor: f64,
    pub(in crate::project_slice) resolution: f64,
    pub(in crate::project_slice) filter_out_gap_fill: f64,
    pub(in crate::project_slice) gap_fill_target: crate::ProcessGapFillTarget,
}

#[derive(Clone, Copy, Debug)]
pub(in crate::project_slice) struct RepresentativeSurface {
    pub(in crate::project_slice) kind: RegionSurfaceKind,
    pub(in crate::project_slice) thickness: f64,
    pub(in crate::project_slice) thickness_layers: u16,
}

pub(in crate::project_slice) struct SurfaceFill {
    pub(in crate::project_slice) region_id: usize,
    pub(in crate::project_slice) representative: RepresentativeSurface,
    pub(in crate::project_slice) expolygons: Vec<ExPolygon>,
    pub(in crate::project_slice) params: SurfaceFillParams,
    pub(in crate::project_slice) region_id_group: Vec<usize>,
    pub(in crate::project_slice) no_overlap_expolygons: Vec<ExPolygon>,
}

pub(in crate::project_slice) struct LockDensityParam {
    pub(in crate::project_slice) density: f32,
    pub(in crate::project_slice) expolygons: Vec<ExPolygon>,
}

pub(in crate::project_slice) struct LockFlowParam {
    pub(in crate::project_slice) flow: Flow,
    pub(in crate::project_slice) expolygons: Vec<ExPolygon>,
}

#[derive(Default)]
pub(in crate::project_slice) struct LockRegionParam {
    pub(in crate::project_slice) skin_density_params: Vec<LockDensityParam>,
    pub(in crate::project_slice) skeleton_density_params: Vec<LockDensityParam>,
    pub(in crate::project_slice) skin_flow_params: Vec<LockFlowParam>,
    pub(in crate::project_slice) skeleton_flow_params: Vec<LockFlowParam>,
}

pub(in crate::project_slice) struct GroupedFills {
    pub(in crate::project_slice) surface_fills: Vec<SurfaceFill>,
    pub(in crate::project_slice) lock_region_param: LockRegionParam,
}

impl GroupedFills {
    pub(super) fn empty() -> Self {
        Self {
            surface_fills: Vec::new(),
            lock_region_param: LockRegionParam::default(),
        }
    }
}

impl RepresentativeSurface {
    pub(super) fn from_parts(
        kind: RegionSurfaceKind,
        thickness: f64,
        thickness_layers: u16,
    ) -> Self {
        Self {
            kind,
            thickness,
            thickness_layers,
        }
    }
}
