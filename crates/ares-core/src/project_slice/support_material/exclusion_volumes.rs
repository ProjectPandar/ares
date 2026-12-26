//! Exclusion-volume trimming of normal support and raft layers.
//!
//! Ported from `OrcaSlicer/src/libslic3r/Support/SupportCommon.cpp:61-183` and
//! `OrcaSlicer/src/libslic3r/ExclusionVolumeGeometry.cpp:58-69,99-184`.

use super::{adhesion::RaftLayerType, grid_generation::GeneratedSupportGeometry};
use crate::{
    DynamicPrintConfig, ObjectOptions, Point3d, ProjectFilamentMapMode, SliceError,
    bed_exclusion::{
        BedExcludeRegion, ExclusionFilamentMap, bed_exclusion_extruder_for_filament,
        get_bed_excluded_regions_by_extruder_at, has_bed_exclude_volumes,
    },
    geometry::{
        ClipperError, ExPolygon, FillRule, JoinType, Point, Polygon,
        difference_polygons_paths_with_safety_offset, offset_expolygons, union_ex,
        union_expolygons,
    },
    options::bed_exclusion::is_auto_filament_map_mode,
    project::raw_settings::RawConfigValue,
    project_slice::{
        centering,
        extruders::collect_project_object_extruders,
        gcode_emit::wipe_tower_estimate::expand_mixed_filaments,
        perimeters::classic::traversal::PreparedPostClassicTraversal,
        raft::{RaftLayerKind, RaftLayerPlan},
    },
};

const EPSILON: f64 = 1e-4;
const Z_EPSILON_MM: f64 = 1e-6;

pub(in crate::project_slice) struct SupportExclusionContext {
    regions_by_extruder: Vec<Vec<BedExcludeRegion>>,
    negative_instance_shifts: Vec<Point>,
    print_extruders: Vec<u32>,
    configured_map: Vec<i32>,
    filament_map_mode: ProjectFilamentMapMode,
    is_bbl: bool,
    mixed_flags: Vec<bool>,
    mixed_components: Vec<String>,
    clearance: i64,
    z_offset: f64,
}

impl SupportExclusionContext {
    pub(in crate::project_slice) fn new(
        traversal: &PreparedPostClassicTraversal,
        object_index: usize,
        z_offset: f64,
    ) -> Result<Option<Self>, SliceError> {
        let settings = &traversal.resolved.views.full;
        let config = DynamicPrintConfig::new(settings)?;
        // Preserve legacy 2D bed_exclude_area output (`SupportCommon.cpp:114-117`).
        if !has_bed_exclude_volumes(&config) {
            return Ok(None);
        }

        let mut regions_by_extruder =
            get_bed_excluded_regions_by_extruder_at(&config, traversal.scale);
        for regions in &mut regions_by_extruder {
            regions.retain(BedExcludeRegion::is_collision_volume);
        }
        if regions_by_extruder.is_empty() || regions_by_extruder.iter().all(Vec::is_empty) {
            return Ok(None);
        }

        let scale = traversal.scale;
        let (ox, oy) = traversal.project.plate_origin();
        let origin_x = scale
            .checked_scale(ox)
            .expect("resolved plate origin has a scaled X offset");
        let origin_y = scale
            .checked_scale(oy)
            .expect("resolved plate origin has a scaled Y offset");

        let (resolved, group) = traversal.print_object_config(object_index);
        let source = &traversal.project.objects()[resolved.source_object_index];
        let center =
            centering::center(source, group, scale).expect("sliced object retains its raw center");
        let negative_instance_shifts = group
            .instance_indices
            .iter()
            .map(|&member| {
                let translation = source.instances()[member]
                    .transform()
                    .transform_point(Point3d::new(0.0, 0.0, 0.0));
                let tx = scale
                    .checked_scale(translation.x)
                    .expect("resolved instance has a scaled X translation");
                let ty = scale
                    .checked_scale(translation.y)
                    .expect("resolved instance has a scaled Y translation");
                let shift_x = (tx + center.x()) - origin_x;
                let shift_y = (ty + center.y()) - origin_y;
                Point::new(-shift_x, -shift_y)
            })
            .collect();

        let print_extruders = collect_print_extruders(traversal);
        let configured_map = traversal
            .resolved
            .applied_filament_map
            .0
            .iter()
            .map(|slot| slot.0)
            .collect();
        let raw = &traversal.project.documents().project_settings_raw;
        let is_bbl = crate::print::validate::project_is_bbl(settings, raw, None)?;
        let mixed_flags = raw_tokens(raw.get("filament_is_mixed"))
            .map(|flag| matches!(flag.as_str(), "1" | "true"))
            .collect();
        let mixed_components = raw.get("filament_mixed_components").map_or_else(
            || vec![String::new()],
            |value| raw_tokens(Some(value)).collect(),
        );
        let clearance = scale.scaled_delta(EPSILON).trunc() as i64;

        Ok(Some(Self {
            regions_by_extruder,
            negative_instance_shifts,
            print_extruders,
            configured_map,
            filament_map_mode: settings.project.gcode.filament_map_mode,
            is_bbl,
            mixed_flags,
            mixed_components,
            clearance,
            z_offset,
        }))
    }

    pub(super) fn trim_geometry(
        &self,
        object: &ObjectOptions,
        geometry: &mut GeneratedSupportGeometry,
    ) -> Result<(), SliceError> {
        let base_filaments = self.support_exclusion_filaments(object, false);
        let interface_filaments = self.support_exclusion_filaments(object, true);
        for layer in &mut geometry.rafts {
            let filaments = if matches!(layer.layer_type, RaftLayerType::Interface) {
                &interface_filaments
            } else {
                &base_filaments
            };
            let excluded = self.excluded_for_layer(layer.print_z, layer.height, filaments)?;
            trim_polygons(&mut layer.polygons, &excluded)?;
            trim_opt(&mut layer.contact_polygons, &excluded)?;
        }
        for layer in &mut geometry.tops {
            let excluded =
                self.excluded_for_layer(layer.print_z, layer.height, &interface_filaments)?;
            trim_polygons(&mut layer.polygons, &excluded)?;
            trim_opt(&mut layer.contact_polygons, &excluded)?;
            trim_opt(&mut layer.overhang_polygons, &excluded)?;
            trim_opt(&mut layer.enforcer_polygons, &excluded)?;
        }
        for layer in &mut geometry.bottoms {
            let excluded =
                self.excluded_for_layer(layer.print_z, layer.height, &interface_filaments)?;
            trim_polygons(&mut layer.polygons, &excluded)?;
        }
        for layer in &mut geometry.bases {
            let excluded = self.excluded_for_layer(layer.print_z, layer.height, &base_filaments)?;
            trim_polygons(&mut layer.polygons, &excluded)?;
        }
        for layer in &mut geometry.interfaces {
            let excluded =
                self.excluded_for_layer(layer.print_z, layer.height, &interface_filaments)?;
            trim_polygons(&mut layer.polygons, &excluded)?;
        }
        for layer in &mut geometry.base_interfaces {
            let excluded = self.excluded_for_layer(layer.print_z, layer.height, &base_filaments)?;
            trim_polygons(&mut layer.polygons, &excluded)?;
        }
        Ok(())
    }

    /// Equivalent trimming on the raft-only `RaftLayerPlan` stream.
    pub(in crate::project_slice) fn trim_raft_plans(
        &self,
        object: &ObjectOptions,
        plans: &mut [RaftLayerPlan],
    ) -> Result<(), SliceError> {
        let base_filaments = self.support_exclusion_filaments(object, false);
        let interface_filaments = self.support_exclusion_filaments(object, true);
        for plan in plans {
            let filaments = match plan.z.kind {
                RaftLayerKind::Base => &base_filaments,
                RaftLayerKind::Interface | RaftLayerKind::Contact => &interface_filaments,
            };
            let excluded = self.excluded_for_layer(plan.z.print_z, plan.z.height, filaments)?;
            trim_polygons(&mut plan.polygons, &excluded)?;
        }
        Ok(())
    }

    /// `SupportCommon.cpp:89-102::support_exclusion_filaments`.
    fn support_exclusion_filaments(
        &self,
        object: &ObjectOptions,
        interface_material: bool,
    ) -> Vec<u32> {
        let configured = if interface_material {
            object.support_interface_filament.0
        } else {
            object.support_filament.0
        };
        if configured > 0 {
            vec![(configured - 1) as u32]
        } else {
            self.print_extruders.clone()
        }
    }

    fn excluded_for_layer(
        &self,
        print_z: f64,
        height: f64,
        filaments: &[u32],
    ) -> Result<Vec<Polygon>, SliceError> {
        let z_max = print_z + self.z_offset;
        let z_min = (print_z - height) + self.z_offset;
        let physical_extruders = self.physical_extruders(filaments);
        let footprints = self
            .active_footprints_for_object(&physical_extruders, (z_min, z_max))
            .map_err(exclusion_error)?;
        Ok(expolygons_to_polygons(footprints))
    }

    /// `ExclusionVolumeGeometry.cpp:120-166::bed_exclusion_physical_extruders`.
    fn physical_extruders(&self, filament_ids: &[u32]) -> Vec<usize> {
        let physical_count = self.regions_by_extruder.len();
        if physical_count == 0 {
            return Vec::new();
        }
        let physical_filaments =
            expand_mixed_filaments(filament_ids, &self.mixed_flags, &self.mixed_components);
        let map = ExclusionFilamentMap {
            configured: &self.configured_map,
            mode: self.filament_map_mode,
            is_bambu: self.is_bbl,
            automatic_map_resolved: !is_auto_filament_map_mode(self.filament_map_mode)
                || !self.is_bbl,
        };
        let mut unresolved = physical_filaments.is_empty();
        let mut result = Vec::with_capacity(physical_filaments.len());
        for filament_id in physical_filaments {
            let resolved =
                bed_exclusion_extruder_for_filament(filament_id as usize, &map, physical_count);
            if resolved >= 0 {
                result.push(resolved as usize);
            } else {
                unresolved = true;
            }
        }
        result.sort_unstable();
        result.dedup();
        if !unresolved && !result.is_empty() {
            return result;
        }
        (0..physical_count).collect()
    }

    /// `ExclusionVolumeGeometry.cpp:168-184::active_bed_exclusion_footprints_for_object`.
    fn active_footprints_for_object(
        &self,
        physical_extruders: &[usize],
        z_range: (f64, f64),
    ) -> Result<Vec<ExPolygon>, ClipperError> {
        let mut combined = Vec::new();
        for &shift in &self.negative_instance_shifts {
            combined.extend(self.active_footprints_for_shift(
                physical_extruders,
                z_range,
                shift,
            )?);
        }
        if combined.is_empty() {
            Ok(Vec::new())
        } else {
            union_expolygons(&combined, &[])
        }
    }

    fn active_footprints_for_shift(
        &self,
        physical_extruders: &[usize],
        z_range: (f64, f64),
        shift: Point,
    ) -> Result<Vec<ExPolygon>, ClipperError> {
        let mut footprints = Vec::new();
        let mut visited = vec![false; self.regions_by_extruder.len()];
        for &extruder_id in physical_extruders {
            if extruder_id >= self.regions_by_extruder.len() || visited[extruder_id] {
                continue;
            }
            visited[extruder_id] = true;
            footprints.extend(
                self.regions_by_extruder[extruder_id]
                    .iter()
                    .filter(|region| {
                        region.polygon.points().len() >= 3
                            && region.z_max >= region.z_min
                            && z_ranges_overlap(z_range, (region.z_min, region.z_max))
                    })
                    .map(|region| translate_polygon(&region.polygon, shift)),
            );
        }
        if footprints.is_empty() {
            return Ok(Vec::new());
        }
        let merged = union_ex(&footprints, FillRule::NonZero)?;
        if self.clearance > 0 {
            offset_expolygons(&merged, self.clearance as f32, JoinType::Miter, 3.0)
        } else {
            Ok(merged)
        }
    }
}

fn collect_print_extruders(traversal: &PreparedPostClassicTraversal) -> Vec<u32> {
    let mut extruders: Vec<u32> = collect_project_object_extruders(
        traversal.project.objects(),
        &traversal.resolved.objects,
        traversal.resolved.logical_filament_count,
    )
    .into_iter()
    .flatten()
    .map(|id| id as u32)
    .collect();
    for resolved in &traversal.resolved.objects {
        let obj = &resolved.object;
        if obj.enable_support.0 || obj.enforce_support_layers.0 > 0 || obj.raft_layers.0 > 0 {
            extruders.extend(
                [obj.support_filament.0, obj.support_interface_filament.0]
                    .into_iter()
                    .filter(|&configured| configured > 0)
                    .map(|configured| (configured - 1) as u32),
            );
        }
    }
    extruders.sort_unstable();
    extruders.dedup();
    extruders
}

fn z_ranges_overlap(first: (f64, f64), second: (f64, f64)) -> bool {
    let (f_min, f_max) = (first.0.min(first.1), first.0.max(first.1));
    let (s_min, s_max) = (second.0.min(second.1), second.0.max(second.1));
    f_max >= s_min - Z_EPSILON_MM && f_min <= s_max + Z_EPSILON_MM
}

fn translate_polygon(polygon: &Polygon, shift: Point) -> Polygon {
    Polygon::new(
        polygon
            .points()
            .iter()
            .map(|point| Point::new(point.x() + shift.x(), point.y() + shift.y()))
            .collect(),
    )
}

fn expolygons_to_polygons(expolygons: Vec<ExPolygon>) -> Vec<Polygon> {
    let mut out = Vec::new();
    for expolygon in expolygons {
        out.push(expolygon.contour().clone());
        out.extend(expolygon.holes().iter().cloned());
    }
    out
}

fn trim_opt(polygons: &mut Option<Vec<Polygon>>, excluded: &[Polygon]) -> Result<(), SliceError> {
    if let Some(polygons) = polygons {
        trim_polygons(polygons, excluded)?;
    }
    Ok(())
}

fn trim_polygons(polygons: &mut Vec<Polygon>, excluded: &[Polygon]) -> Result<(), SliceError> {
    if !polygons.is_empty() && !excluded.is_empty() {
        *polygons = difference_polygons_paths_with_safety_offset(polygons, excluded)
            .map_err(exclusion_error)?;
    }
    Ok(())
}

fn raw_tokens(value: Option<&RawConfigValue>) -> impl Iterator<Item = String> + '_ {
    value.into_iter().flat_map(|value| {
        (0..value.len()).map(move |index| {
            value
                .element(index)
                .and_then(RawConfigValue::token)
                .unwrap_or_default()
        })
    })
}

fn exclusion_error(error: ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("support exclusion volume geometry: {error:?}"))
}
