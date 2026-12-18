//! Explicit outer/inner brim per PrintObject, rewriting the simple
//! `outer_inner_brim_area` + `makeBrimInfillImpl` path
//! (`Brim.cpp:421-570,819-878`).

use crate::{
    ProcessBrimType, SliceError,
    project::effective_config::usage::has_brim,
    project_slice::perimeters::{
        classic::traversal::PreparedPostClassicTraversal, flow::build_nonbridging_flow,
    },
    project_slice::support_material::InstalledSupportLayer,
};

impl BrimPlan {
    pub(super) fn generate_all<'a>(
        traversal: &PreparedPostClassicTraversal,
        support: &[Vec<InstalledSupportLayer>],
        tower_exclusions: &[crate::geometry::ExPolygon],
        first_layer_regions: impl Fn(
            usize,
        )
            -> &'a [crate::project_slice::extrusion_islands::RegionToolUsage],
    ) -> Result<GeneratedBrims, SliceError> {
        // Brim.cpp:944: belt brim is not part of the plate brim map.
        let belt_printer = traversal
            .resolved
            .views
            .full
            .printer
            .remaining
            .belt_printer
            .0;
        // Print.cpp:852-855,3863-3867: any eligible object enables planar
        // brim generation. Print.hpp:419-423 excludes raft objects from
        // that decision, not from the subsequent geometry pass.
        if belt_printer
            || !(0..traversal.objects.len()).any(|index| {
                let (object, _) = traversal.print_object_config(index);
                has_brim(&object.object, owner::has_brim_points(traversal, index))
            })
        {
            return Ok(GeneratedBrims {
                plans: (0..traversal.objects.len()).map(|_| None).collect(),
                owner_area_bounds: vec![None; traversal.objects.len()],
            });
        }
        let mut areas = (0..traversal.objects.len())
            .map(|_| None)
            .collect::<Vec<_>>();
        let mut no_brim_area = Vec::new();
        let mut object_islands = Vec::new();
        let combine = traversal.resolved.views.full.process.print.combine_brims.0;
        for index in owner::generation_order(traversal) {
            if let Some((area, forbidden)) = Self::prepare_area(
                traversal,
                support,
                first_layer_regions(index),
                index,
                owner::PlateMasks {
                    no_brim_area: &mut no_brim_area,
                    object_islands: &mut object_islands,
                },
            )? {
                no_brim_area.extend(forbidden);
                areas[index] = Some(area);
            }
        }
        // Brim.cpp:687-751,947-958: clipping and retention run for both
        // modes. Only uncombined brims subtract earlier claims.
        for area in areas.iter_mut().flatten() {
            area.clip_entries(traversal, &no_brim_area, tower_exclusions)?;
        }
        owner::retain_contacts(&mut areas, &object_islands)?;
        if !combine {
            let mut claimed = Vec::new();
            for entry in areas
                .iter_mut()
                .flatten()
                .flat_map(|area| &mut area.entries)
            {
                let assigned = crate::geometry::difference_ex(&entry.area, &claimed)
                    .map_err(brim_geometry_error)?;
                claimed.extend(assigned.iter().cloned());
                entry.area = assigned;
            }
        }
        let owner_area_bounds = areas
            .iter()
            .map(|area| area.as_ref().and_then(owner::Area::bounds))
            .collect();
        let plans = areas
            .into_iter()
            .enumerate()
            .map(|(index, area)| match area {
                Some(area) => area.finish(traversal, index, &no_brim_area, tower_exclusions),
                None => Ok(None),
            })
            .collect::<Result<_, _>>()?;
        Ok(GeneratedBrims {
            plans,
            owner_area_bounds,
        })
    }

    fn prepare_area(
        traversal: &PreparedPostClassicTraversal,
        support: &[Vec<InstalledSupportLayer>],
        first_layer_regions: &[crate::project_slice::extrusion_islands::RegionToolUsage],
        object_index: usize,
        plate_masks: owner::PlateMasks<'_>,
    ) -> Result<Option<(owner::Area, Vec<crate::geometry::ExPolygon>)>, SliceError> {
        let (resolved, _) = traversal.print_object_config(object_index);
        let options = &resolved.object;
        let brim_points_present = owner::has_brim_points(traversal, object_index);
        // Brim.cpp:501-503,582-594: painted outer brim has no width condition.
        let emits_brim = matches!(
            options.brim_type,
            ProcessBrimType::AutoBrim
                | ProcessBrimType::OuterOnly
                | ProcessBrimType::InnerOnly
                | ProcessBrimType::OuterAndInner
                | ProcessBrimType::BrimEars
                | ProcessBrimType::Painted
                | ProcessBrimType::LeadingEdgeOnly
        ) && (options.brim_type == ProcessBrimType::AutoBrim
            || options.brim_width.0 > 0.0
            || (options.brim_type == ProcessBrimType::Painted && brim_points_present));
        let object = &traversal.objects[object_index]
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object
            .object;
        let Some(raw) = object
            .as_parts()
            .1
            .first()
            .filter(|layer| !layer.is_empty())
        else {
            return Ok(None);
        };
        let efc_bottom = outline::efc_enabled(options)
            .then(|| outline::bottom_regions(object, traversal.scale))
            .transpose()?;
        let gap = scaled_f32(traversal.scale, options.brim_object_gap.0)?;
        // Brim.cpp:618 uses the fixed SCALED_RESOLUTION for this offset.
        let resolution = scaled_f64(traversal.scale, 0.0125)?;
        let islands =
            outline::object_islands(efc_bottom.as_deref().unwrap_or(raw), gap, resolution)?;
        // Brim.cpp:618–628 adds islands to both masks even without a brim entry.
        owner::append_mask(plate_masks.no_brim_area, traversal, object_index, &islands);
        owner::append_mask(
            plate_masks.object_islands,
            traversal,
            object_index,
            &islands,
        );
        if !emits_brim
            && !matches!(
                options.brim_type,
                ProcessBrimType::NoBrim | ProcessBrimType::OuterOnly
            )
        {
            return Ok(None);
        }
        let volume_slices = object.volume_slices().to_vec();
        let grouping_resolution = scaled_f64(
            traversal.scale,
            traversal.resolved.views.full.process.print.resolution.0,
        )?;
        let offset_value = scaled_f64(traversal.scale, 0.05)?;
        let volume_groups =
            groups::group_volume_slices(volume_slices, raw, grouping_resolution, offset_value)?;

        let full = &traversal.resolved.views.full;
        let print = &full.process.print;
        // Print::brim_flow (Print.cpp:2007-2025) selects Print-wide
        // defaults, independently of the object whose brim is generated.
        let region = traversal
            .resolved
            .objects
            .iter()
            .flat_map(|object| &object.all_regions)
            .next()
            .expect("Print retains its first registered region");
        let (first_object, _) = traversal.print_object_config(0);
        let width = if print.initial_layer_line_width.is_non_positive() {
            if region.inner_wall_line_width.is_non_positive() {
                first_object.object.line_width
            } else {
                region.inner_wall_line_width
            }
        } else {
            print.initial_layer_line_width
        };
        let nozzles = &full.project.print.nozzle_diameter.0;
        let nozzle = nozzles
            .get(region.outer_wall_filament_id.0 as usize - 1)
            .unwrap_or(&nozzles[0])
            .0 as f32;
        let flow =
            build_nonbridging_flow(width, print.initial_layer_print_height.0 as f32, nozzle)?;
        let scale = traversal.scale;
        // Flow.hpp:71, Brim.cpp:496–498: truncate spacing once. Derive the
        // double millimeters and float scaled spacing from that integer.
        let spacing_units = geometry::scaled_coord(scale, f64::from(flow.spacing))?;
        let spacing = spacing_units as f32;
        if !emits_brim {
            let mask = groups::non_emitting_mask(
                &volume_groups,
                efc_bottom.as_deref(),
                options.brim_type,
                spacing,
            )?;
            owner::append_mask(plate_masks.no_brim_area, traversal, object_index, &mask);
            return Ok(None);
        }
        let source = outline::select(raw.clone(), efc_bottom.as_deref())?;
        let spacing_mm = scale.unscale(spacing_units);
        let brim_width_mm = geometry::even_width_mm(options.brim_width.0, spacing_mm);
        // Brim.cpp:354-361,582-594: painted discs use point radii, not width.
        let painted_with_points =
            options.brim_type == ProcessBrimType::Painted && brim_points_present;
        if brim_width_mm <= 0.0
            && options.brim_type != ProcessBrimType::AutoBrim
            && !painted_with_points
        {
            return Ok(None);
        }

        // Brim.cpp:497, libslic3r.h:106: double scale_ directly to float.
        let brim_width = scale.scaled_delta(brim_width_mm) as f32;

        // Brim.cpp:501-508,635-665: automatic brim is an outer brim.
        // First-layer tree contours or normal fill spacing coverage join
        // the no-brim area independently of width selection.
        let support_mask = if matches!(
            options.brim_type,
            ProcessBrimType::AutoBrim
                | ProcessBrimType::OuterOnly
                | ProcessBrimType::OuterAndInner
                | ProcessBrimType::InnerOnly
                | ProcessBrimType::BrimEars
                | ProcessBrimType::Painted
                | ProcessBrimType::LeadingEdgeOnly
        ) {
            match support.get(object_index).and_then(|layers| layers.first()) {
                Some(first) => super::footprint::support_no_brim(first.inner_tree, first, scale)
                    .map_err(brim_geometry_error)?,
                None => Vec::new(),
            }
        } else {
            Vec::new()
        };
        let (brim_area, inner) = if options.brim_type == ProcessBrimType::InnerOnly {
            let area = crate::brims::inner::area(&source, gap, brim_width, spacing, resolution)?;
            // :558-560 adds no hole-mask for InnerOnly; the support
            // no-brim mask is the separate :590-634 source.
            let mut forbidden = area.forbidden;
            forbidden.extend(support_mask);
            (area.area, forbidden)
        } else if options.brim_type == ProcessBrimType::OuterAndInner {
            let outer = geometry::outer_width(brim_width, spacing);
            let area = crate::brims::combined::area(&source, gap, (outer, brim_width), resolution)?;
            // Both predicates are true: only objectIsland is forbidden,
            // without the no-inner/no-outer masks (Brim.cpp:560-570); the
            // support no-brim mask is a separate :590-634 source.
            let mut forbidden = area.object_islands;
            forbidden.extend(support_mask);
            (area.area, forbidden)
        } else if options.brim_type == ProcessBrimType::Painted {
            // Brim.cpp:456-458/:537: the painted call site replaces the
            // auto ears with per-point discs (make_brim_ears :354-412;
            // empty point set keeps the plan empty, :359-361).
            let points = owner::painted_points(traversal, object_index);
            // Outer-only still contributes a hole mask without painted points.
            if points.is_empty() && !options.brim_ears_outer_only.0 {
                return Ok(None);
            }
            // Brim.cpp:363-367: raw lslices for island matching and the
            // lazily-built EFC outline (:112-118) for the painted-ear
            // snap (:392-411); :468-472 already swapped `source` to the
            // EFC outline via outline::select.
            let raw_outline = raw.clone();
            let efc_outline = efc_bottom.clone();
            let area = crate::brims::ears::painted(
                &source,
                crate::brims::ears::PaintedParameters {
                    outer_only: options.brim_ears_outer_only.0,
                    gap,
                    spacing,
                    width: brim_width,
                    resolution,
                    scale,
                    points,
                    raw_outline,
                    efc_outline,
                },
            )?;
            let mut forbidden = area.forbidden;
            forbidden.extend(support_mask);
            (area.area, forbidden)
        } else if options.brim_type == ProcessBrimType::BrimEars {
            let mut area = crate::brims::ears::area(
                &source,
                crate::brims::ears::AreaParameters {
                    outer_only: options.brim_ears_outer_only.0,
                    gap,
                    width: brim_width,
                    spacing,
                    resolution,
                    detection_length: scale
                        .checked_scale(options.brim_ears_detection_length.0)
                        .expect("validated brim detection length"),
                    max_angle: options.brim_ears_max_angle.0,
                },
            )?;
            area.forbidden.extend(support_mask);
            (area.area, area.forbidden)
        } else if options.brim_type == ProcessBrimType::AutoBrim {
            // Brim.cpp:565–576 applies brim_width_mod independently to each
            // ExPolygon before make_brim, so islands do not share a clamp.
            let mut area = Vec::new();
            let mut forbidden = Vec::new();
            let volume_materials = groups::volume_materials(
                traversal,
                object_index,
                &full.filament.gcode.filament_type.0,
            );
            let auto_context = AutoGroupContext {
                traversal,
                object_index,
                max_speed: speed::find_max_speed(traversal, object_index),
                adhesion: groups::object_adhesion(
                    traversal,
                    object_index,
                    first_layer_regions,
                    &volume_materials,
                ),
                spacing_mm,
                scale,
                gap,
                spacing,
                resolution,
                volume_materials: &volume_materials,
                efc_bottom: efc_bottom.as_deref(),
            };
            for group in &volume_groups {
                let (group_area, group_forbidden) = auto_group_area(&auto_context, group)?;
                area.extend(group_area);
                forbidden.extend(group_forbidden);
            }
            forbidden.extend(support_mask);
            (area, forbidden)
        } else {
            let outer_width = geometry::outer_width(brim_width, spacing);
            let area = crate::brims::outer::area(&source, gap, outer_width, spacing, resolution)?;
            let mut forbidden = area.forbidden;
            forbidden.extend(support_mask);
            (area.area, forbidden)
        };
        // Print.cpp:4188-4193, GCode.cpp:5991-6082: generation is
        // per-instance for every print sequence — the by-object emission
        // consumes the same instance-keyed map.
        let (entries, forbidden) = owner::append(traversal, object_index, (&brim_area, &inner));
        Ok(Some((
            owner::Area {
                entries,
                flow,
                spacing,
                resolution: grouping_resolution,
                logical_filament: region.outer_wall_filament_id.0 as usize - 1,
                collision_volumes: bed_area::collision_volume_source(
                    traversal,
                    object_index,
                    first_layer_regions,
                )?,
            },
            forbidden,
        )))
    }
}

use auto::{AutoGroupContext, auto_group_area};
pub(super) use geometry::{geometry_error as brim_geometry_error, scaled_f32, scaled_f64};

mod geometry;
mod groups;
mod types;
pub(in crate::project_slice) use groups::first_layer_groups;
pub(super) use types::{BrimPlan, GeneratedBrims};
mod auto;
mod bed_area;
mod combined;
mod speed;
pub(super) use combined::{GroupBrim, group_brims};
mod emit;
pub(super) mod outline;
mod owner;
