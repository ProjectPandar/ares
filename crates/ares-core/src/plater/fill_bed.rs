//! "Fill bed with copies" / "Fill bed with instances" (`FillBedJob.cpp:41-441` and
//! `Plater.cpp:19417-19433` at v2.5.0-beta `40ecc66f`). See
//! `docs/architecture/2026-12-22-plater-fill-bed.md`.

use super::plate_list::BoundingBox as PlateBounds;
use super::plate_list::{InstanceKey, PlateList};
use super::{ArrangeSettings, PlaterSession, arrange_job, transformation};
use crate::SliceError;
use crate::arrangement::{
    ArrangeConfig, ArrangeParams, ArrangePolygon, Bed, SCALING_FACTOR, arrange,
    bed_exclusion_applies, get_shrink_bedpts, update_arrange_params,
    update_selected_items_inflation, update_unselected_items_inflation,
};
use crate::geometry::{BoundingBox as ShapeBounds, JoinType, Polygon, offset_expolygon};
use crate::profiles::VendorType;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;

#[path = "fill_bed/grid.rs"]
mod grid;

/// `PartPlateList::MAX_PLATES_COUNT` (`PartPlate.hpp`).
const MAX_PLATES_COUNT: i32 = 36;
/// `preprocess_exclude_areas` default `num_plates` (`PartPlate.hpp:1047-1048`).
const EXCLUSION_PLATES: i32 = 16;
/// `scaled<double>(1.) * scaled(1.)`.
const AREA_SCALE: f64 = 1_000_000_000_000.0;

struct Selected {
    /// `None` for a candidate copied by the fill; `Some` for an existing instance.
    key: Option<InstanceKey>,
    ap: ArrangePolygon,
}

struct FillJob {
    selected: Vec<Selected>,
    unselected: Vec<ArrangePolygon>,
    params: ArrangeParams,
    config: ArrangeConfig,
    full: DynamicPrintConfig,
    current: usize,
    source: InstanceKey,
    instances: bool,
}

impl PlaterSession {
    /// `Plater::fill_bed_with_copies` (`Plater.cpp:19417-19424`): appends copies of the selected
    /// object until the current plate is filled (`FillBedJob` with `m_instances = false`).
    pub fn fill_bed_with_copies(
        &mut self,
        target: InstanceKey,
        settings: ArrangeSettings,
    ) -> Result<usize, SliceError> {
        self.fill_bed(target, settings, false)
    }

    /// `Plater::fill_bed_with_instances` (`Plater.cpp:19426-19433`): appends instances of the
    /// selected object until the current plate is filled (`m_instances = true`).
    pub fn fill_bed_with_instances(
        &mut self,
        target: InstanceKey,
        settings: ArrangeSettings,
    ) -> Result<usize, SliceError> {
        self.fill_bed(target, settings, true)
    }

    fn fill_bed(
        &mut self,
        target: InstanceKey,
        settings: ArrangeSettings,
        instances: bool,
    ) -> Result<usize, SliceError> {
        self.check(target.0, target.1)?;
        if let Some(plate) = self.plates.holding_plate(target) {
            self.current_plate = plate;
        }
        let current = self.current_plate;
        let full = arrange_job::full_config(&self.project)?;
        let config = arrange_job::params::arrange_config(self.project.settings())?;
        let sequence =
            arrange_job::prepare::real_print_sequence(&self.project, &self.plates, current);
        let skirt = self.current_print_skirt_offset()?;
        let mut params = arrange_job::params::arrange_params(
            self.project.settings(),
            settings,
            skirt,
            Some(sequence),
        );
        params.compacted_tower = !params.is_seq_print
            && crate::project_slice::gcode_emit::wipe_tower_sparse_layers_skipped(
                self.project.settings(),
            );
        let mut job = FillJob {
            selected: Vec::new(),
            unselected: Vec::new(),
            params,
            config,
            full,
            current,
            source: target,
            instances,
        };
        prepare(self, &mut job)?;
        if job.selected.is_empty() {
            return Ok(0);
        }
        run(self, &mut job)?;
        finalize(self, job)
    }
}

fn inside_plate(plate: &PlateBounds, bbox: ShapeBounds) -> bool {
    let min = bbox.min();
    let max = bbox.max();
    let min = [
        min.x() as f64 * SCALING_FACTOR,
        min.y() as f64 * SCALING_FACTOR,
    ];
    let max = [
        max.x() as f64 * SCALING_FACTOR,
        max.y() as f64 * SCALING_FACTOR,
    ];
    plate.0[0] <= min[0] && max[0] <= plate.1[0] && plate.0[1] <= min[1] && max[1] <= plate.1[1]
}

fn prepare(session: &PlaterSession, job: &mut FillJob) -> Result<(), SliceError> {
    let plate_origin = session.plates.plate_origin(job.current);
    let plate_box = session.plates.plate_box(plate_origin);
    for (object_index, object) in session.project.objects().iter().enumerate() {
        for (instance_index, instance) in object.instances().iter().enumerate() {
            let key = (object_index, instance_index);
            let mut ap = arrange_job::polygon::instance_arrange_polygon(&session.project, key);
            session.set_bed_exclusion_extruders(&mut ap, (key, job.current), &job.full);
            let inside = ShapeBounds::from_expolygon(&ap.transformed_poly())
                .is_some_and(|bbox| inside_plate(&plate_box, bbox));
            if object_index == job.source.0 && instance.printable() {
                ap.priority += 1;
                ap.itemid = job.selected.len() as i32;
                job.selected.push(Selected { key: Some(key), ap });
            } else if inside {
                session.plates.localize_onto_bed(&mut ap, job.current);
                ap.bed_idx = 0;
                ap.itemid = job.unselected.len() as i32;
                job.unselected.push(ap);
            }
        }
    }
    if job.selected.is_empty() {
        return Ok(());
    }
    let exclusions =
        arrange_job::exclusion_items(session.project.settings(), &job.full, EXCLUSION_PLATES, 0);
    job.unselected.extend(exclusions);
    job.params.excluded_regions = arrange_job::exclusion_items(
        session.project.settings(),
        &job.full,
        1,
        (1.0 / SCALING_FACTOR) as i64,
    );
    let selected_aps: Vec<ArrangePolygon> = job
        .selected
        .iter()
        .map(|selected| selected.ap.clone())
        .collect();
    let zones = session.plates.imex_zones(&session.project, &job.full);
    let mut positions = session.tower_positions();
    let shown = session.shown_towers((&job.full, &zones), &mut positions, None)?;
    if let Some(Some(tower)) = shown.get(job.current) {
        let ap = tower.arrange_polygon();
        let ap = session.grow_tower_polygon(ap, &mut job.params, &selected_aps)?;
        job.unselected.push(ap);
    }
    add_candidates(session, job);
    Ok(())
}

fn add_candidates(session: &PlaterSession, job: &mut FillJob) {
    let template_poly = job.selected[0].ap.poly.clone();
    let offset = (job.params.min_obj_distance / 2) as f32;
    let offset_polys =
        offset_expolygon(&template_poly, offset, JoinType::Miter, 3.0).unwrap_or_default();
    let poly = offset_polys.first().unwrap_or(&template_poly);
    let poly_area = poly.area().abs() / AREA_SCALE;
    if poly_area <= 0.0 {
        return;
    }
    let fill_template = &job.selected[0].ap;
    let unsel_area = job
        .unselected
        .iter()
        .filter(|ap| {
            ap.bed_idx == job.current as i32
                && (!ap.is_bed_exclusion || bed_exclusion_applies(fill_template, ap))
        })
        .map(|ap| ap.poly.area().abs())
        .sum::<f64>()
        / AREA_SCALE;
    let fixed_area = unsel_area + job.selected.len() as f64 * poly_area;
    let bed_area = Polygon::new(job.config.bed_shape.clone()).area().abs() / AREA_SCALE;
    let needed = ((bed_area - fixed_area) / poly_area) as i32;
    let mut template = arrange_job::polygon::instance_arrange_polygon(&session.project, job.source);
    session.set_bed_exclusion_extruders(&mut template, (job.source, job.current), &job.full);
    for _ in 0..needed.max(0) {
        let mut ap = template.clone();
        ap.poly = template_poly.clone();
        ap.bed_idx = MAX_PLATES_COUNT;
        ap.itemid = -1;
        job.selected.push(Selected { key: None, ap });
    }
}

fn run(session: &PlaterSession, job: &mut FillJob) -> Result<(), SliceError> {
    let selected_count = job.selected.len();
    let mut aps: Vec<ArrangePolygon> = job
        .selected
        .iter()
        .map(|selected| selected.ap.clone())
        .collect();
    let mut unselected = std::mem::take(&mut job.unselected);
    update_arrange_params(&mut job.params, &job.config, &aps);
    if session.vendor_type == VendorType::MarlinBbl
        && job.params.avoid_extrusion_cali_region
        && job.full.option("scan_first_layer").bool()
    {
        unselected.extend(PlateList::nonprefered_areas(MAX_PLATES_COUNT));
    }
    update_selected_items_inflation(&mut aps, &job.config, &mut job.params);
    update_unselected_items_inflation(&mut unselected, &job.config, &job.params);
    let bedpts = get_shrink_bedpts(&job.config, &job.params);
    job.params.do_final_align = session.vendor_type != VendorType::MarlinBbl;
    if selected_count > 100 {
        grid::place(session, &mut aps, &unselected)?;
    } else {
        arrange(
            &mut aps,
            &unselected,
            &Bed::from_points(&bedpts),
            &job.params,
        );
    }
    for (selected, ap) in job.selected.iter_mut().zip(aps) {
        selected.ap = ap;
    }
    Ok(())
}

fn finalize(session: &mut PlaterSession, job: FillJob) -> Result<usize, crate::SliceError> {
    let added = job
        .selected
        .iter()
        .filter(|selected| selected.ap.priority == 0 && selected.ap.bed_idx == 0)
        .count();
    if added == 0 {
        return Ok(0);
    }
    let reposition = job.selected.len() <= 100;
    for selected in job.selected {
        let mut ap = selected.ap;
        if ap.bed_idx != 0 {
            continue;
        }
        ap.bed_idx = job.current as i32;
        if reposition {
            session.plates.move_to_plate(&mut ap, true);
        }
        match selected.key {
            Some(key) => apply_item(session, key, &ap, None)?,
            None => append_item(session, job.source, job.instances, &ap)?,
        }
    }
    Ok(added)
}

fn apply_item(
    session: &mut PlaterSession,
    (object, instance): InstanceKey,
    ap: &ArrangePolygon,
    update: Option<bool>,
) -> Result<(), crate::SliceError> {
    if !ap.is_arranged() {
        return Ok(());
    }
    let item = &session.project.objects()[object];
    let id = (item.id(), item.instances()[instance].instance_id());
    let transform = item.instances()[instance].transform();
    let rotated = transformation::with_axis_rotation(transform, 2, ap.rotation);
    let z = rotated.as_matrix()[2][3];
    let x = ap.translation.x() as f64 * SCALING_FACTOR;
    let y = ap.translation.y() as f64 * SCALING_FACTOR;
    let moved = transformation::with_offset(rotated, [x, y, z]);
    session
        .project
        .set_instance_transform(object, instance, moved);
    session.arrange_orders.insert(id, ap.itemid);
    match update {
        Some(is_new) => session.notify_instance_update((object, instance), is_new),
        None => {
            session.register_instance_update((object, instance));
            Ok(())
        }
    }
}

fn append_item(
    session: &mut PlaterSession,
    source: InstanceKey,
    instances: bool,
    ap: &ArrangePolygon,
) -> Result<(), crate::SliceError> {
    if instances {
        let object = source.0;
        let instance = session.project.objects()[object].instances().len();
        let ids = [session.next_instance_id(object), session.next_identify_id()];
        session.project.add_instance_copy(object, source.1, ids);
        apply_item(session, (object, instance), ap, Some(true))?;
    } else {
        let object = source.0;
        let name = session.project.objects()[object].name().to_owned();
        let identity = session.next_identify_id();
        let appended = session.project.append_fill_object(object, identity);
        session
            .project
            .set_object_name(appended, format!("{name} {}", ap.itemid));
        let count = session.project.objects()[appended].instances().len();
        for instance in 0..count {
            let update = (instance == 0).then_some(true);
            apply_item(session, (appended, instance), ap, update)?;
        }
    }
    Ok(())
}
