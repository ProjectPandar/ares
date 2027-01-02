//! IDEX/IQEX plate mode state (`PartPlate::get_imex_mode`, `get_effective_imex_mode`,
//! `set_imex_mode`, `has_imex_multimaterial_conflict`, `PartPlate.cpp:459-507,1267-1324`) and
//! per-head filament map (`PartPlate.cpp:509-540`, `IMEXFilamentPickerPopover.cpp:28-147`).

use std::collections::BTreeMap;

use super::PlaterSession;
use super::imex_warnings::collect_imex_warnings;
use crate::SliceError;
use crate::Transform3d;
use crate::arrangement::imex::BoundingBoxf;
use crate::arrangement::imex_zones::ImexZoneLayout;
use crate::arrangement::imex_zones::{
    IMEX_GHOST_MAX_HEADS, IMEX_PRIMARY_MODE, ImexRole, find_active_tools,
    group_imex_active_tools_by_gantry, imex_head_transform, imex_mirror_axis_for, imex_mode_kind,
    imex_primary_tool_for_mode, parse_imex_active_tools, parse_imex_head_filament_map,
    resolve_filament_for_head,
};
use crate::arrangement::imex_zones::{ImexMarkerInput, ImexMarkerPlan, resolve_imex_marker_plan};
use crate::options::ImexVizTheme;
use crate::options::PrinterGCodeSourceOptions;
use crate::options::effective_physical_extruder_map;
use crate::project::Project;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{ConfigOverrides, ProfileRequest};

/// One plate's visual zone rectangles (`PartPlate::calc_imex_zones`, `PartPlate.cpp:672-740`), in
/// bed/world millimetres. Empty when the plate has no parallel zone layout.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlateImexZones {
    pub copy: Vec<BoundingBoxf>,
    pub mirror: Vec<BoundingBoxf>,
    pub collision: Vec<BoundingBoxf>,
    pub margin: Vec<BoundingBoxf>,
}

impl PlateImexZones {
    fn from_layout(layout: Option<&ImexZoneLayout>) -> Self {
        let Some(layout) = layout else {
            return Self::default();
        };
        let xy = |b: &crate::arrangement::imex_zones::BoundingBoxf3| BoundingBoxf {
            min: [b.min[0], b.min[1]],
            max: [b.max[0], b.max[1]],
        };
        Self {
            copy: layout.copy_zones.clone(),
            mirror: layout.mirror_zones.clone(),
            collision: layout.collision_zones.iter().map(xy).collect(),
            margin: layout.margin_bands.clone(),
        }
    }
}

/// One ghost head of a plate (`PartPlate::calc_imex_ghosts`, `PartPlate.cpp:895-1050`): its
/// transform is `imex_head_transform(...)`, before the live instance matrix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateImexGhost {
    pub head: i32,
    /// 1-based filament slot whose colour the ghost draws; `None` for the unprintable colour.
    pub filament: Option<i32>,
    /// Row-major 4x4 head transform (`Transform3d::to_column_major` for Three.js).
    pub transform: Transform3d,
}

/// One plate's IDEX/IQEX state, read from the edited printer and process presets.
#[derive(Clone, Debug, PartialEq)]
pub struct PlateImexState {
    pub stored: String,
    pub effective: String,
    pub kind: &'static str,
    pub conflict: bool,
    /// `PartPlate::get_imex_head_filament_map` (`PartPlate.cpp:509-516`): head -> 1-based filament slot.
    pub head_filament_map: BTreeMap<i32, i32>,
    /// The visual zone rectangles of `compute_imex_zone_layout` for this plate.
    pub zones: PlateImexZones,
    /// Secondary heads rendered as ghosts on this plate (`calc_imex_ghosts`).
    pub ghosts: Vec<PlateImexGhost>,
    /// Preview marker plan (`GCodeViewer::resolve_imex_marker_plan`), empty when not IMEX.
    pub markers: ImexMarkerPlan,
    /// Pre-slice warning lines (`collect_imex_warnings`, `Plater.cpp:13650-13785`).
    pub warnings: Vec<String>,
}

/// `Plater::select_plate_by_hover_id`'s IMEX query: `is_imex`, the ordered choices and every
/// plate's stored, effective, kind and conflict, composed from the edited presets.
#[derive(Clone, Debug, PartialEq)]
pub struct PlateImexModes {
    pub is_imex: bool,
    pub choices: Vec<String>,
    /// `effective_physical_extruder_map` results: physical head -> its 1-based filament slots.
    pub head_filaments: BTreeMap<i32, Vec<i32>>,
    /// Printer preset's `imex_viz_theme` (`PartPlate::render_imex_zones`).
    pub viz_theme: ImexVizTheme,
    pub plates: Vec<PlateImexState>,
}

impl PlaterSession {
    /// `PartPlate::set_imex_mode` (`PartPlate.cpp:489-499`): empty or `"primary"` erases the
    /// plate's key; anything else stores it. The plate's own slice snapshot is dropped.
    pub fn set_plate_imex_mode(&mut self, plate: usize, mode: &str) -> Result<bool, SliceError> {
        let Some(item) = self.plates.plates.get_mut(plate) else {
            return Err(SliceError::InvalidInput(format!(
                "there is no plate {plate}"
            )));
        };
        let next = if mode.is_empty() || mode == IMEX_PRIMARY_MODE {
            None
        } else {
            Some(mode.to_owned())
        };
        let changed = item.imex_mode != next;
        if changed {
            item.imex_mode = next;
            self.window_slices.remove(&(plate as u32 + 1));
        }
        Ok(changed)
    }

    /// `PartPlate::get_imex_head_filament_map` (`PartPlate.cpp:509-516`): the plate's own map,
    /// head -> 1-based filament slot; empty when the key is absent.
    pub fn plate_imex_head_filament_map(
        &self,
        plate: usize,
    ) -> Result<BTreeMap<i32, i32>, SliceError> {
        let item = self
            .plates
            .plates
            .get(plate)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no plate {plate}")))?;
        Ok(item
            .imex_head_filament_map
            .as_deref()
            .map(parse_head_filament_map)
            .unwrap_or_default())
    }

    /// `PartPlate::set_imex_head_filament_map` (`PartPlate.cpp:518-536`) with the picker's
    /// default-erase invariant (`IMEXFilamentPickerPopover.cpp:135-142`): an entry equal to the
    /// head's first routed filament is dropped; an empty map removes the key and invalidates the
    /// plate's stored slice.
    pub fn set_plate_imex_head_filament_map(
        &mut self,
        plate: usize,
        map: &BTreeMap<i32, i32>,
    ) -> Result<bool, SliceError> {
        let settings = self.project.settings();
        let pem = effective_physical_extruder_map(
            Some(&settings.printer.gcode.physical_extruder_map),
            settings.project.print.nozzle_diameter.0.len(),
        );
        let default_for = |head: i32| {
            pem.0
                .iter()
                .position(|route| route.0 == head)
                .map(|index| index as i32 + 1)
        };
        let kept: BTreeMap<i32, i32> = map
            .iter()
            .filter(|entry| default_for(*entry.0) != Some(*entry.1))
            .map(|(&head, &slot)| (head, slot))
            .collect();
        let next = if kept.is_empty() {
            None
        } else {
            Some(format_head_filament_map(&kept))
        };
        let Some(item) = self.plates.plates.get_mut(plate) else {
            return Err(SliceError::InvalidInput(format!(
                "there is no plate {plate}"
            )));
        };
        let changed = item.imex_head_filament_map != next;
        if changed {
            item.imex_head_filament_map = next;
            self.window_slices.remove(&(plate as u32 + 1));
        }
        Ok(changed)
    }

    /// `PartPlate::get_imex_mode` (`PartPlate.cpp:459-465`): the plate's stored mode, or Primary.
    pub fn plate_imex_mode(&self, plate: usize) -> Result<String, SliceError> {
        let item = self
            .plates
            .plates
            .get(plate)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no plate {plate}")))?;
        Ok(item
            .imex_mode
            .as_deref()
            .filter(|mode| !mode.is_empty())
            .unwrap_or(IMEX_PRIMARY_MODE)
            .to_owned())
    }

    /// The IMEX state from the session's own opened config (the CLI/project's config).
    pub fn plate_imex_modes(&self) -> Result<PlateImexModes, SliceError> {
        self.imex_modes_for_project(&self.project)
    }

    /// The IMEX state composed with `overrides` over the opened project config.
    pub fn plate_imex_modes_with_overrides(
        &self,
        overrides: &ConfigOverrides,
    ) -> Result<PlateImexModes, SliceError> {
        self.with_session_project(overrides, |project| self.imex_modes_for_project(project))
    }

    /// The IMEX state composed from the selected presets and their edits.
    pub fn plate_imex_modes_with_profiles<'a>(
        &self,
        request: impl ProfileRequest<'a>,
    ) -> Result<PlateImexModes, SliceError> {
        self.with_profile_project(request, |project| self.imex_modes_for_project(project))
    }

    fn imex_modes_for_project(&self, project: &Project) -> Result<PlateImexModes, SliceError> {
        let printer = &project.settings().printer.gcode;
        let process_mode = project
            .settings()
            .process
            .object
            .imex_parallel_mode
            .0
            .as_str();
        let config = DynamicPrintConfig::new(project.settings())?;
        // `get_extruders` reads the plate's cached `instance_outside_set`; `set_imex_mode`
        // (`PartPlate.cpp:489-499`) invalidates zones but not that cache, so the filament
        // roster is the plate's contents, not what the zones would exclude.
        let zones = vec![Default::default(); self.plates.plates.len()];
        let shape = crate::project::plate_bounds::shape(project.settings());
        let layouts = self.plates.imex_zones_with_shape(project, &config, shape);
        let pem = effective_physical_extruder_map(
            Some(&printer.physical_extruder_map),
            project.settings().project.print.nozzle_diameter.0.len(),
        );
        let firmware_managed = project
            .settings()
            .printer
            .remaining
            .imex_firmware_managed_zones
            .0;
        let mixed = project
            .documents()
            .project_settings_raw
            .get("filament_is_mixed");
        let mut plates = Vec::with_capacity(self.plates.plates.len());
        for index in 0..self.plates.plates.len() {
            let stored = self.plate_imex_mode(index)?;
            let effective = effective_imex_mode(&stored, process_mode);
            let kind = imex_mode_kind_for(printer, &effective);
            let used = self.plates.plate_extruders_with(
                index,
                (&self.project, &config, &zones),
                true,
                false,
            )?;
            let used: Vec<usize> = used
                .into_iter()
                .filter(|&slot| slot > 0)
                .map(|slot| (slot - 1) as usize)
                .collect();
            let conflict = crate::print::validate::imex::has_imex_multimaterial_conflict(
                printer, mixed, &used, &effective,
            );
            let head_filament_map = self.plate_imex_head_filament_map(index)?;
            let used_1b = self.plates.plate_extruders_with(
                index,
                (&self.project, &config, &zones),
                true,
                true,
            )?;
            let warnings =
                collect_imex_warnings(project.settings(), &effective, &used_1b, &head_filament_map);
            let origin = self.plates.plates[index].origin;
            let extents = BoundingBoxf {
                min: [shape.0[0] + origin[0], shape.0[1] + origin[1]],
                max: [shape.1[0] + origin[0], shape.1[1] + origin[1]],
            };
            let ghosts = plate_ghosts(PlateGhostInput {
                printer,
                firmware_managed,
                active_mode: &effective,
                plate_map: &head_filament_map,
                pem: &pem.0,
                layout: layouts.get(index),
                bed_extents: extents,
            });
            let markers = if printer.is_imex.0 {
                resolve_imex_marker_plan(ImexMarkerInput {
                    printer_cfg: &config,
                    mode: &effective,
                    bed_extents: extents,
                    plate_map: &head_filament_map,
                    pem: &pem.0,
                })
            } else {
                ImexMarkerPlan::default()
            };
            plates.push(PlateImexState {
                stored,
                effective,
                kind,
                conflict,
                head_filament_map,
                zones: PlateImexZones::from_layout(layouts.get(index)),
                ghosts,
                markers,
                warnings,
            });
        }
        Ok(PlateImexModes {
            is_imex: printer.is_imex.0,
            choices: imex_mode_choices_for(printer),
            head_filaments: head_filaments_for(project),
            viz_theme: project.settings().printer.remaining.imex_viz_theme,
            plates,
        })
    }
}

fn effective_imex_mode(stored: &str, process: &str) -> String {
    if !stored.is_empty() && stored != IMEX_PRIMARY_MODE {
        return stored.to_owned();
    }
    if process.is_empty() {
        IMEX_PRIMARY_MODE.to_owned()
    } else {
        process.to_owned()
    }
}

fn imex_mode_choices_for(printer: &PrinterGCodeSourceOptions) -> Vec<String> {
    let mut choices = vec![IMEX_PRIMARY_MODE.to_owned()];
    for name in &printer.imex_mode_names.0 {
        if !name.is_empty() && !choices.contains(name) {
            choices.push(name.clone());
        }
    }
    choices
}

fn imex_mode_kind_for(printer: &PrinterGCodeSourceOptions, mode: &str) -> &'static str {
    if !printer.is_imex.0 || mode == IMEX_PRIMARY_MODE {
        return "primary";
    }
    let tools = find_active_tools(
        &printer.imex_mode_names.0,
        &printer.imex_mode_active_tools.0,
        mode,
    );
    if tools.is_empty() || imex_primary_tool_for_mode(&tools) < 0 {
        return "primary";
    }
    imex_mode_kind(&tools).as_str()
}

fn parse_head_filament_map(source: &str) -> BTreeMap<i32, i32> {
    parse_imex_head_filament_map(source)
        .into_iter()
        .map(|(head, slot)| (head, slot as i32 + 1))
        .collect()
}

fn format_head_filament_map(map: &BTreeMap<i32, i32>) -> String {
    map.iter()
        .map(|(head, slot)| format!("{head}:{slot}"))
        .collect::<Vec<_>>()
        .join(",")
}

fn head_filaments_for(project: &Project) -> BTreeMap<i32, Vec<i32>> {
    let settings = project.settings();
    let pem = effective_physical_extruder_map(
        Some(&settings.printer.gcode.physical_extruder_map),
        settings.project.print.nozzle_diameter.0.len(),
    );
    let mut heads: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
    for (index, route) in pem.0.iter().enumerate() {
        heads.entry(route.0).or_default().push(index as i32 + 1);
    }
    heads
}

struct PlateGhostInput<'a> {
    printer: &'a PrinterGCodeSourceOptions,
    firmware_managed: bool,
    active_mode: &'a str,
    plate_map: &'a BTreeMap<i32, i32>,
    pem: &'a [crate::OrcaInt],
    layout: Option<&'a ImexZoneLayout>,
    bed_extents: BoundingBoxf,
}

fn plate_ghosts(input: PlateGhostInput<'_>) -> Vec<PlateImexGhost> {
    let PlateGhostInput {
        printer,
        firmware_managed,
        active_mode,
        plate_map,
        pem,
        layout,
        bed_extents,
    } = input;
    if !printer.is_imex.0
        || active_mode.is_empty()
        || active_mode == IMEX_PRIMARY_MODE
        || firmware_managed
    {
        return Vec::new();
    }
    let active_tools = find_active_tools(
        &printer.imex_mode_names.0,
        &printer.imex_mode_active_tools.0,
        active_mode,
    );
    if active_tools.is_empty() {
        return Vec::new();
    }
    let primary_phys = imex_primary_tool_for_mode(&active_tools);
    if primary_phys < 0 {
        return Vec::new();
    }
    let tpg = printer.imex_tools_per_gantry.0.max(1);
    let groups = group_imex_active_tools_by_gantry(&active_tools, tpg).groups;
    let is_aggregated = |phys: i32| {
        groups
            .iter()
            .any(|group| group.gantry_index == phys / tpg && group.aggregate)
    };
    let skip_for_aggregation = |phys: i32| {
        groups.iter().any(|group| {
            group.gantry_index == phys / tpg && group.aggregate && phys != group.representative_phys
        })
    };
    let center_for = |phys: i32| -> [f64; 2] {
        layout
            .and_then(|layout| layout.head_zone_centers.get(&phys).copied())
            .unwrap_or([0.0, 0.0])
    };
    let primary_off = center_for(primary_phys);
    let bed_x_center = 0.5 * (bed_extents.min[0] + bed_extents.max[0]);
    let mut ghosts = Vec::new();
    for (phys, role) in parse_imex_active_tools(&active_tools) {
        if phys == primary_phys
            || phys >= IMEX_GHOST_MAX_HEADS
            || role == ImexRole::Span
            || skip_for_aggregation(phys)
        {
            continue;
        }
        let target_off = center_for(phys);
        let (pri_center, gantry_offset) = if is_aggregated(phys) {
            let aggregated_primary = [bed_x_center, primary_off[1]];
            let aggregated_target = [bed_x_center, target_off[1]];
            (
                aggregated_primary,
                [
                    aggregated_target[0] - aggregated_primary[0],
                    aggregated_target[1] - aggregated_primary[1],
                ],
            )
        } else {
            (
                primary_off,
                [
                    target_off[0] - primary_off[0],
                    target_off[1] - primary_off[1],
                ],
            )
        };
        let transform = imex_head_transform(
            role,
            gantry_offset,
            pri_center,
            imex_mirror_axis_for(primary_phys, phys, tpg),
        );
        ghosts.push(PlateImexGhost {
            head: phys,
            filament: resolve_filament_for_head(plate_map, pem, phys).map(|slot| slot as i32 + 1),
            transform,
        });
    }
    ghosts
}
