use std::mem;

use crate::{
    FloatOrPercent, ObjectOptions, OrcaFloats, Project, SliceError, SlicerContext,
    geometry::{CoordinateScale, ExPolygon},
    project::effective_config::types::BoundedResolvedProjectConfig,
};

use super::{
    PreparedPostRegions, ProjectBytes, hole_to_polyhole,
    load_stages::prepare_post_interlocking,
    region_slices::{PostRegionPrintObject, RegionSurface},
};

mod multi_region;
mod plugin;
mod preflight;
mod prepare;
mod single_region;
mod xy;

pub(in crate::project_slice) use prepare::apply_project_compensation;

use preflight::{PreparedObjectCompensation, prepare_object_compensation};
use single_region::{apply_single_region_compensation, build_lslices};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::project_slice) struct ValidatedTask22mConfig {
    pub(in crate::project_slice) compensation_mm: f64,
    pub(in crate::project_slice) xy_contour_mm: f64,
    pub(in crate::project_slice) xy_hole_mm: f64,
    pub(in crate::project_slice) compensation_layers: usize,
    pub(in crate::project_slice) raft_layers: i32,
    pub(in crate::project_slice) object_line_width: FloatOrPercent,
    pub(in crate::project_slice) closing_radius_mm: f64,
}

pub(in crate::project_slice) fn validate_task22m_configs(
    objects: &[&ObjectOptions],
) -> Result<Vec<ValidatedTask22mConfig>, SliceError> {
    objects
        .iter()
        .map(|options| {
            let compensation_mm = options.elefant_foot_compensation.0;
            if !compensation_mm.is_finite() || compensation_mm < 0.0 {
                return Err(invalid("invalid Orca option elefant_foot_compensation"));
            }

            let raw_layers = options.elefant_foot_compensation_layers.0;
            if raw_layers <= 0 {
                return Err(invalid(
                    "invalid Orca option elefant_foot_compensation_layers",
                ));
            }
            let compensation_layers = usize::try_from(raw_layers)
                .expect("a positive i32 compensation layer count must fit usize");

            let xy_hole_mm = options.xy_hole_compensation.0;
            let xy_contour_mm = options.xy_contour_compensation.0;
            if !xy_hole_mm.is_finite() {
                return Err(invalid("invalid Orca option xy_hole_compensation"));
            }
            if !xy_contour_mm.is_finite() {
                return Err(invalid("invalid Orca option xy_contour_compensation"));
            }

            Ok(ValidatedTask22mConfig {
                compensation_mm,
                xy_contour_mm,
                xy_hole_mm,
                compensation_layers,
                raft_layers: options.raft_layers.0,
                object_line_width: options.line_width,
                closing_radius_mm: options.slice_closing_radius.0,
            })
        })
        .collect()
}

fn invalid(message: &str) -> SliceError {
    SliceError::InvalidInput(message.to_owned())
}

type ValidateTask22mConfigs =
    fn(&[&ObjectOptions]) -> Result<Vec<ValidatedTask22mConfig>, SliceError>;
const _: ValidateTask22mConfigs = validate_task22m_configs;

#[derive(Clone)]
pub(in crate::project_slice) struct PostCompensationPrintObject {
    post_regions: PostRegionPrintObject,
    volume_slices: Vec<RawBrimVolume>,
    first_layer_groups: Option<Vec<RawFirstLayerGroup>>,
    lslices: Vec<Vec<ExPolygon>>,
    raw_slices: Vec<Vec<Vec<ExPolygon>>>,
}

#[derive(Clone)]
pub(in crate::project_slice) struct RawFirstLayerGroup {
    pub(in crate::project_slice) group_id: u64,
    pub(in crate::project_slice) volume_ids: Vec<usize>,
    pub(in crate::project_slice) slices: Vec<ExPolygon>,
}

#[derive(Clone)]
pub(in crate::project_slice) struct RawBrimVolume {
    pub(in crate::project_slice) source_volume_index: usize,
    pub(in crate::project_slice) volume_type: crate::ProjectVolumeType,
    pub(in crate::project_slice) layers: Vec<Vec<ExPolygon>>,
}

impl PostCompensationPrintObject {
    pub(super) fn from_loaded(
        post_regions: PostRegionPrintObject,
        first_layer_groups: Vec<RawFirstLayerGroup>,
        lslices: Vec<Vec<ExPolygon>>,
        raw_slices: Vec<Vec<Vec<ExPolygon>>>,
    ) -> Self {
        Self {
            post_regions,
            volume_slices: Vec::new(),
            first_layer_groups: Some(first_layer_groups),
            lslices,
            raw_slices,
        }
    }

    pub(in crate::project_slice) fn set_identity(&mut self, source: usize, transform: usize) {
        self.post_regions.plan.source_object_index = source;
        self.post_regions.plan.transform_index = transform;
    }

    pub(in crate::project_slice) fn volume_slices(&self) -> &[RawBrimVolume] {
        &self.volume_slices
    }

    pub(in crate::project_slice) fn loaded_first_layer_groups(
        &self,
    ) -> Option<&[RawFirstLayerGroup]> {
        self.first_layer_groups.as_deref()
    }

    pub(in crate::project_slice) fn set_first_layer_groups(
        &mut self,
        groups: Vec<RawFirstLayerGroup>,
    ) {
        self.first_layer_groups = Some(groups);
    }

    pub(super) fn as_parts(&self) -> (&PostRegionPrintObject, &[Vec<ExPolygon>]) {
        (&self.post_regions, &self.lslices)
    }

    pub(super) fn raw_slices(&self, region_index: usize, layer_index: usize) -> &[ExPolygon] {
        &self.raw_slices[region_index][layer_index]
    }

    /// Mutable `(post_regions, lslices)` access for
    /// `hole_to_polyhole::transform` (`PrintObject.cpp:189-295`), which
    /// rewrites region surface holes and the `lslices` clones in place.
    pub(super) fn polyhole_parts_mut(
        &mut self,
    ) -> (&mut PostRegionPrintObject, &mut Vec<Vec<ExPolygon>>) {
        (&mut self.post_regions, &mut self.lslices)
    }
}

pub(super) struct PreparedPostCompensation {
    pub(super) project: Project,
    pub(super) resolved: BoundedResolvedProjectConfig,
    pub(super) config_block: Option<Vec<u8>>,
    pub(super) scale: CoordinateScale,
    pub(super) objects: Vec<PostCompensationPrintObject>,
    pub(super) validation_warnings: Vec<&'static str>,
    pub(super) reuse_shared: bool,
    pub(super) loaded: Option<super::slicedata::load::LoadedSlice>,
}

pub(super) fn prepare_post_compensation<'a>(
    project: impl ProjectBytes<'a>,
    context: &mut SlicerContext<'_>,
) -> Result<PreparedPostCompensation, SliceError> {
    let cancel = context.cancel_ref();
    let PreparedPostRegions {
        mut project,
        resolved,
        config_block,
        scale,
        objects,
        painting,
        validation_warnings,
        loaded,
    } = prepare_post_interlocking(
        project.into_plate_input(),
        cancel,
        context.reuses_shared_clone_geometry(),
        context.slicedata_load.as_ref(),
    )?;
    if loaded.is_some() {
        cancel.check()?;
        return Ok(PreparedPostCompensation {
            project,
            resolved,
            config_block,
            scale,
            objects: Vec::new(),
            validation_warnings,
            reuse_shared: context.reuses_shared_clone_geometry(),
            loaded,
        });
    }
    if let Some(report) = context.cli_bed_reduction()
        && let Some((old, new)) = project.pending_bed_reduction.take()
    {
        report(old, new);
    }
    cancel.check()?;
    if context.has_plugin_session() {
        context.select_plugins(
            &resolved.views.full,
            project.documents().project_settings_raw.get("plugins"),
        )?;
    }
    let initial_layer_width = resolved.views.full.process.print.initial_layer_line_width;
    let nozzle_diameters = resolved.nozzle_diameters(&resolved.applied_filament_map);
    let mut objects = apply_project_compensation(
        objects,
        &resolved.objects,
        initial_layer_width,
        nozzle_diameters,
        (
            scale,
            painting.iter().map(|metadata| metadata.active),
            context,
        ),
    )?;
    let resolution = resolved.views.full.process.print.resolution.0;
    for object in &mut objects {
        let groups = {
            let (_, lslices) = object.as_parts();
            let first = lslices.first().map_or(&[][..], Vec::as_slice);
            crate::project_slice::gcode_emit::first_layer_groups_for_volumes(
                object.volume_slices(),
                first,
                resolution,
                scale,
            )?
        };
        object.set_first_layer_groups(groups);
    }
    Ok(PreparedPostCompensation {
        project,
        resolved,
        config_block,
        scale,
        objects,
        validation_warnings,
        reuse_shared: context.reuses_shared_clone_geometry(),
        loaded: None,
    })
}

fn validate_structures(objects: &[PostRegionPrintObject]) {
    for object in objects {
        let layer_count = object.plan.layers.len();
        for region in &object.regions {
            assert_eq!(
                region.layers.len(),
                layer_count,
                "Task 22M region layers must match the retained plan"
            );
        }
    }
}

fn apply_object_compensation(
    mut object: PostRegionPrintObject,
    prepared: PreparedObjectCompensation,
    (object_index, nozzle_diameters, scale, closing_epsilon, context): (
        usize,
        &OrcaFloats,
        CoordinateScale,
        Option<f32>,
        &mut SlicerContext<'_>,
    ),
) -> Result<PostCompensationPrintObject, SliceError> {
    let cancel = context.cancel_token();
    let volume_slices = mem::take(&mut object.volume_slices)
        .into_iter()
        .map(|volume| RawBrimVolume {
            source_volume_index: volume.source_volume_index(),
            volume_type: volume.volume_type(),
            layers: volume.into_layers(),
        })
        .collect::<Vec<_>>();
    let backups = if object.regions.len() > 1 {
        multi_region::apply(
            &mut object.regions,
            &prepared,
            scale,
            closing_epsilon,
            &cancel,
        )?
    } else {
        apply_single_region_compensation(&mut object.regions, prepared, scale, &cancel)?
    };

    let lslices = build_lslices(&object, backups, &cancel)?;
    // `PrintObjectSlice.cpp:847`: `_transform_hole_to_polyholes` runs
    // after `slice_volumes` (which includes this XY/EFC compensation,
    // `PrintObjectSlice.cpp:1250+`) and before `backup_untyped_slices`
    // (:851-867) — the `raw_slices` snapshot below therefore already
    // sees the polyhole points, matching `Layer::backup_untyped_slices`.
    let mut wrapped = PostCompensationPrintObject {
        post_regions: object,
        volume_slices,
        first_layer_groups: None,
        lslices,
        raw_slices: Vec::new(),
    };
    hole_to_polyhole::transform(&mut wrapped, nozzle_diameters, scale);
    let PostCompensationPrintObject {
        post_regions: mut object,
        volume_slices,
        mut lslices,
        ..
    } = wrapped;
    plugin::run_slice_hook(object_index, &mut object, &mut lslices, scale, context)?;
    // Layer::backup_untyped_slices saves regions, not the elephant-foot lslices backup.
    let raw_slices = object
        .regions
        .iter()
        .map(|region| {
            region
                .layers
                .iter()
                .map(|layer| {
                    layer
                        .surfaces
                        .iter()
                        .map(|surface| surface.as_parts().1.clone())
                        .collect()
                })
                .collect()
        })
        .collect();
    Ok(PostCompensationPrintObject {
        post_regions: object,
        volume_slices,
        first_layer_groups: None,
        lslices,
        raw_slices,
    })
}

fn geometry_error() -> SliceError {
    invalid(
        "project elephant-foot compensation geometry is nonfinite or outside the supported Clipper range",
    )
}
