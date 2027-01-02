//! The GUI arrange job (`src/slic3r/GUI/Jobs/ArrangeJob.cpp` at v2.5.0-beta `345efec64`) on the
//! plater session: `prepare`, `check_unprintable`, `process` and `finalize`
//! (`:342-414, 532-599, 632-965`) over the plate list, running `arrangement::arrange`, with the
//! prime tower, the IDEX/IQEX zones, locked plates, the nozzles' shared bed and the first-layer-scan
//! calibration region. Per-object skirts are not ported yet; projects needing them are rejected.

mod belt_regions;
mod cli;
pub(crate) use cli::{
    arrange_cli_assembly, arrange_cli_plain_project, arrange_cli_plain_project_with_order,
    arrange_cli_project_plate, arrange_cli_saved_project, arrange_cli_stl,
    arrange_cli_stl_with_options, arrange_cli_stl_with_options_prepared, place_cli_assembly_list,
};
mod finalize;
mod imex;
mod nozzle_ids;
mod object_skirt;
pub(in crate::plater) mod params;
pub(super) use params::shared_poly;
pub(in crate::plater) mod polygon;
pub(super) mod prepare;
mod wipe_tower;

pub(super) use prepare::plate_sequence;
pub(super) use wipe_tower::{TowerPositions, check_positions_for_new_plate, set_at};
pub(in crate::plater) use wipe_tower::{brim_slab, shell_box};

pub(crate) use polygon::{convex_hull_2d, instance_hull_frame};

use std::collections::{BTreeMap, BTreeSet};

use super::PlaterSession;
use super::plate_list::PlateList;
use crate::SliceError;
use crate::arrangement::imex::ImexArranger;
use crate::arrangement::{
    ArrangeParams, ArrangePolygon, Bed, SCALING_FACTOR, arrange, get_shrink_bedpts,
    update_arrange_items,
};
use crate::geometry::fixed_gcc_sort_by;
use crate::options::{ProcessTimelapseType, ProjectSettings};
use crate::profiles::VendorType;
use crate::project::plate_bounds::SCENE_EPSILON;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;

/// Which instances an arrange moves (`Job::JobPrepareState`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArrangeScope {
    /// `PREPARE_STATE_DEFAULT`: every instance on an unlocked plate (`prepare_all`).
    All,
    /// `PREPARE_STATE_MENU`: the instances on the plate at this 0-based index, the others
    /// left where they are (`prepare_partplate`).
    CurrentPlate(usize),
}

/// `GLCanvas3D::ArrangeSettings` (`GLCanvas3D.hpp:603-614`) of the FFF settings set in use;
/// `is_seq_print` follows the global `print_sequence` (`GLCanvas3D.cpp:1563-1580`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArrangeSettings {
    /// mm; 0 spaces the items automatically.
    pub distance: f32,
    pub enable_rotation: bool,
    pub allow_multi_materials_on_same_plate: bool,
    pub avoid_extrusion_cali_region: bool,
    pub align_to_y_axis: bool,
}

/// `prepare_partplate`'s warning for a locked plate (`ArrangeJob.cpp:548-552`).
const LOCKED_PLATE: &str = "This plate is locked.\nCannot auto-arrange on this plate.";

/// `MAX_NUM_PLATES` the GUI job reserves exclusion areas on (`ArrangeJob.cpp:410`).
const MAX_NUM_PLATES: i32 = 36;
/// The global CLI call uses the `num_plates` default (`OrcaSlicer.cpp:5727`,
/// `PartPlate.hpp:1047-1048`).
const CLI_EXCLUSION_PLATES: i32 = 16;

/// `prepare_wipe_tower`'s `need_wipe_tower` (`ArrangeJob.cpp:442-489`).
fn needs_wipe_tower(
    settings: &ProjectSettings,
    params: &ArrangeParams,
    selected: &[ArrangePolygon],
) -> bool {
    let print = &settings.process.print;
    if params.is_belt || !print.enable_prime_tower.0 || params.is_seq_print {
        return false;
    }
    if print.timelapse_type == ProcessTimelapseType::Smooth {
        return true;
    }
    if selected
        .iter()
        .any(|item| item.extrude_ids.iter().collect::<BTreeSet<_>>().len() > 1)
    {
        return true;
    }
    if !params.allow_multi_materials_on_same_plate {
        return false;
    }
    let mut by_bed_temperature = BTreeMap::<i32, BTreeSet<i32>>::new();
    for item in selected {
        by_bed_temperature
            .entry(item.bed_temp)
            .or_default()
            .extend(&item.extrude_ids);
    }
    by_bed_temperature.values().any(|ids| ids.len() > 1)
}

/// The exclusion areas of `preprocess_exclude_areas` as fixed items on `num_plates` beds.
pub(in crate::plater) fn exclusion_items(
    settings: &ProjectSettings,
    full: &DynamicPrintConfig,
    num_plates: i32,
    inflation: i64,
) -> Vec<ArrangePolygon> {
    let to_pairs =
        |points: &[crate::options::Point2d]| points.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>();
    let wrapping = settings
        .process
        .gcode
        .enable_wrapping_detection
        .0
        .then(|| to_pairs(&settings.printer.gcode.wrapping_exclude_area.0));
    let excluded = to_pairs(&settings.printer.remaining.bed_exclude_area.0);
    PlateList::exclude_areas(wrapping.as_deref(), &excluded, full, num_plates, inflation)
}

/// The typed project settings plus the raw mixed-filament columns that size the CLI tower.
pub(in crate::plater) fn full_config(
    project: &crate::Project,
) -> Result<DynamicPrintConfig, SliceError> {
    super::slice_tower_fit::tower_config(project, None)
}

pub(in crate::plater) fn prepared_full_config(
    project: &crate::Project,
    preparation: &crate::options::flush_matrix::PreparationContext,
    overrides: &crate::ConfigOverrides,
) -> Result<DynamicPrintConfig, SliceError> {
    super::slice_tower_fit::prepared_tower_config(project, Some((preparation, overrides)))
}

struct ArrangeRun<'a> {
    origin: ArrangeOrigin,
    prepared_full: Option<&'a DynamicPrintConfig>,
}

impl PlaterSession {
    fn locked_plate_arrange(&mut self, origin: ArrangeOrigin) -> Result<(), SliceError> {
        if matches!(origin, ArrangeOrigin::Gui) {
            self.plate_info_notices.push(LOCKED_PLATE.to_owned());
            return Ok(());
        }
        Err(SliceError::InvalidInput(LOCKED_PLATE.to_owned()))
    }

    /// Arranges the `scope` instances (`ArrangeJob::prepare`, `process` and `finalize`,
    /// `ArrangeJob.cpp:632-965`).
    pub fn arrange(
        &mut self,
        scope: ArrangeScope,
        settings: ArrangeSettings,
    ) -> Result<(), SliceError> {
        self.arrange_job(
            scope,
            settings,
            ArrangeRun {
                origin: ArrangeOrigin::Gui,
                prepared_full: None,
            },
        )
    }

    fn arrange_job(
        &mut self,
        scope: ArrangeScope,
        settings: ArrangeSettings,
        run: ArrangeRun<'_>,
    ) -> Result<(), SliceError> {
        let ArrangeRun {
            origin,
            prepared_full,
        } = run;
        if matches!(origin, ArrangeOrigin::Gui) {
            self.plate_info_notices.clear();
        }
        let current = match scope {
            ArrangeScope::All => None,
            ArrangeScope::CurrentPlate(plate) if plate < self.plates.plates.len() => {
                // The plate's arrange icon selects its plate first.
                self.current_plate = plate;
                // `prepare_partplate` (`ArrangeJob.cpp:540-552`): an empty plate arranges
                // nothing, a locked one warns and arranges nothing.
                let target = &self.plates.plates[plate];
                if !target.instances.is_empty() && target.locked {
                    return self.locked_plate_arrange(origin);
                }
                Some(plate)
            }
            ArrangeScope::CurrentPlate(plate) => {
                return Err(SliceError::InvalidInput(format!(
                    "there is no plate {plate}"
                )));
            }
        };
        let cli_global = matches!((scope, &origin), (ArrangeScope::All, ArrangeOrigin::Cli));
        let cli_tower_loop = cli_global;
        let project_settings = self.project.settings();
        let plate_sequence =
            current.map(|plate| prepare::real_print_sequence(&self.project, &self.plates, plate));
        let skirt_offset = match origin {
            ArrangeOrigin::Gui => self.current_print_skirt_offset()?,
            ArrangeOrigin::Cli => 0.0,
        };
        let mut params =
            params::arrange_params(project_settings, settings, skirt_offset, plate_sequence);
        if matches!(origin, ArrangeOrigin::Gui) {
            params::init_belt_params(project_settings, &mut params);
            params.compacted_tower = !params.is_seq_print
                && crate::project_slice::gcode_emit::wipe_tower_sparse_layers_skipped(
                    project_settings,
                );
        }
        let config = params::arrange_config(project_settings)?;
        let full = match prepared_full {
            Some(full) => full.clone(),
            None => full_config(&self.project)?,
        };
        let zones = self.plates.imex_zones(&self.project, &full);
        let skip_belt_purge_prism = matches!(origin, ArrangeOrigin::Gui);
        let (mut prepared, uncompatible) = match current {
            None => {
                let uncompatible = match origin {
                    ArrangeOrigin::Gui => {
                        prepare::lock_uncompatible_plates(&self.project, &mut self.plates)
                    }
                    // Only the GUI job locks these plates (`ArrangeJob.cpp:346-354`).
                    ArrangeOrigin::Cli => Vec::new(),
                };
                (self.prepare_all(&full, skip_belt_purge_prism), uncompatible)
            }
            Some(plate) => (
                self.prepare_partplate(plate, &full, skip_belt_purge_prism),
                Vec::new(),
            ),
        };
        if matches!(origin, ArrangeOrigin::Gui) && current.is_none() && prepared.selected.is_empty()
        {
            let text = if prepared.locked.is_empty() {
                "No arrangeable objects are selected."
            } else {
                "All the selected objects are on a locked plate.\nCannot auto-arrange these objects."
            };
            self.plate_info_notices.push(text.to_owned());
        }
        if matches!(origin, ArrangeOrigin::Gui) {
            let zero_size: Vec<String> = prepared
                .selected
                .iter()
                .filter(|(_, ap)| ap.poly.area() < 0.001)
                .map(|(_, ap)| format!("Object {} has zero size and can't be arranged.", ap.name))
                .collect();
            self.plate_info_notices.extend(zero_size);
        }
        // Arrange.cpp skips empty contours. Keep their seeded placements for writeback.
        let (selected, empty): (Vec<_>, Vec<_>) = prepared
            .selected
            .into_iter()
            .partition(|(_, ap)| !ap.poly.contour().points().is_empty());
        let aps: Vec<ArrangePolygon> = selected.iter().map(|(_, ap)| ap.clone()).collect();
        let mut positions = self.tower_positions();
        let (mut unselected, mut cli_tower_updated) = if cli_tower_loop {
            (Vec::new(), false)
        } else {
            let shown = self.shown_towers((&full, &zones), &mut positions, None)?;
            let unselected = match current {
                None => self.prepare_wipe_tower(
                    (&full, &zones),
                    (&positions, &shown),
                    &mut params,
                    &aps,
                )?,
                Some(plate) => shown[plate]
                    .iter()
                    .map(|tower| tower.arrange_polygon())
                    .map(|ap| self.grow_tower_polygon(ap, &mut params, &aps))
                    .collect::<Result<Vec<_>, _>>()?,
            };
            (unselected, false)
        };
        let exclusion_plates = if cli_global {
            CLI_EXCLUSION_PLATES.min(MAX_NUM_PLATES)
        } else {
            MAX_NUM_PLATES
        };
        let beds = current.map_or(exclusion_plates, |plate| plate as i32 + 1);
        unselected.extend(exclusion_items(project_settings, &full, beds, 0));
        if cli_tower_loop {
            let (towers, updated) =
                self.cli_project_wipe_towers((&full, &zones), &mut positions)?;
            cli_tower_updated = updated;
            unselected.extend(towers);
        }
        if matches!(origin, ArrangeOrigin::Gui) {
            let belt_items =
                belt_regions::belt_region_items(&aps, &unselected, &full, &params, beds);
            unselected.extend(belt_items);
        }
        let kept = match origin {
            // check_unprintable (`ArrangeJob.cpp:697-720`)
            ArrangeOrigin::Gui => {
                let printable_height = f64::from(params.printable_height);
                let (kept, too_small_or_tall): (Vec<_>, Vec<_>) =
                    selected.into_iter().partition(|(_, ap)| {
                        !(ap.poly.area() < 0.001 || ap.height > printable_height + SCENE_EPSILON)
                    });
                prepared.unprintable.extend(too_small_or_tall);
                kept
            }
            // The CLI arranges every printable instance (`OrcaSlicer.cpp:5691-5711`).
            ArrangeOrigin::Cli => selected,
        };
        // process (`ArrangeJob.cpp:722-805`)
        let (keys, mut items): (Vec<_>, Vec<_>) = kept.into_iter().unzip();
        // The extrusion and hand-eye calibration region of a first-layer-scanning Bambu Lab
        // printer (`ArrangeJob.cpp:732-734`, `is_bbl_vendor`, `PresetBundle.hpp:374`).
        if self.vendor_type == VendorType::MarlinBbl
            && params.avoid_extrusion_cali_region
            && full.option("scan_first_layer").bool()
        {
            unselected.extend(PlateList::nonprefered_areas(MAX_NUM_PLATES));
        }
        update_arrange_items(&mut items, &mut unselected, &config, &mut params);
        // Keep the parts on IDEX/IQEX plates in their primary zones (`ArrangeJob.cpp:743-746`).
        // Only the GUI arrange builds IMEX zones; the CLI global arrange has no IMEX arranger
        // (`OrcaSlicer.cpp:5619-6093`).
        let shrink_bed = get_shrink_bedpts(&config, &params);
        let imex_input = if matches!(origin, ArrangeOrigin::Gui) {
            imex::prepare_imex_zones(&self.plates, &zones, current, &full)
        } else {
            Default::default()
        };
        let imex = ImexArranger::new(&imex_input, &params, &shrink_bed);
        let bed = Bed::from_points(&imex.bed_shape());
        imex.add_keep_outs(&mut unselected);
        params.excluded_regions =
            exclusion_items(project_settings, &full, 1, (1.0 / SCALING_FACTOR) as i64);
        let before = if imex.active() {
            items.clone()
        } else {
            Vec::new()
        };
        arrange(&mut items, &unselected, &bed, &params);
        if matches!(origin, ArrangeOrigin::Cli) {
            // The CLI arranges its unprintable items too (`OrcaSlicer.cpp:6012`).
            let (keys, mut unprintable): (Vec<_>, Vec<_>) =
                std::mem::take(&mut prepared.unprintable)
                    .into_iter()
                    .unzip();
            arrange(
                &mut unprintable,
                &[],
                &Bed::from_points(&shrink_bed),
                &params,
            );
            prepared.unprintable = keys.into_iter().zip(unprintable).collect();
        }
        imex.finish(&mut items, &before, &unselected, &params);
        prepared.selected = keys.into_iter().zip(items).chain(empty).collect();
        fixed_gcc_sort_by(&mut prepared.selected, |a, b| a.1.itemid < b.1.itemid);
        // `finalize` would create a plate on an emptied position list: refused before it changes
        // anything, with the print-sequence locks released. Only GUI `create_plate` populates
        // default wipe tower positions (`PartPlate.cpp:6636-6639`).
        if matches!(origin, ArrangeOrigin::Gui)
            && current.is_none()
            && prepared
                .selected
                .iter()
                .any(|(_, ap)| self.plates.needs_new_plate(ap))
            && let Err(error) = check_positions_for_new_plate(&positions)
        {
            for &plate in &uncompatible {
                self.plates.plates[plate].locked = false;
            }
            return Err(error);
        }
        let plates_before = self.plates.plates.len();
        self.finalize(prepared, current, &uncompatible, &full)?;
        if matches!(origin, ArrangeOrigin::Gui) {
            self.place_new_towers(&full, &mut positions, plates_before)?;
        }
        if !cli_tower_loop || cli_tower_updated {
            self.wipe_tower = Some(positions);
        }
        Ok(())
    }
}

enum ArrangeOrigin {
    Gui,
    Cli,
}
