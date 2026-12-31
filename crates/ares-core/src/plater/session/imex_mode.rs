//! IDEX/IQEX plate mode state (`PartPlate::get_imex_mode`, `get_effective_imex_mode`,
//! `set_imex_mode`, `has_imex_multimaterial_conflict`, `PartPlate.cpp:459-507,1267-1324`).

use super::PlaterSession;
use crate::SliceError;
use crate::arrangement::imex_zones::{
    IMEX_PRIMARY_MODE, find_active_tools, imex_mode_kind, imex_primary_tool_for_mode,
};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;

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

    /// `PartPlate::get_effective_imex_mode` (`PartPlate.cpp:469-487`): the stored non-Primary
    /// mode wins, else the process preset's `imex_parallel_mode`, else Primary.
    pub fn plate_effective_imex_mode(&self, plate: usize) -> Result<String, SliceError> {
        let stored = self.plate_imex_mode(plate)?;
        if stored != IMEX_PRIMARY_MODE {
            return Ok(stored);
        }
        let process = self
            .project
            .settings()
            .process
            .object
            .imex_parallel_mode
            .0
            .clone();
        Ok(if process.is_empty() {
            IMEX_PRIMARY_MODE.to_owned()
        } else {
            process
        })
    }

    /// `imex_plate_mode_choices` (`IMEXHelpers.cpp:669-676`): Primary first, then each named mode
    /// once in table order; empty names and repeated names are skipped.
    pub fn imex_mode_choices(&self) -> Vec<String> {
        let names = &self.project.settings().printer.gcode.imex_mode_names.0;
        let mut choices = vec![IMEX_PRIMARY_MODE.to_owned()];
        for name in names {
            if !name.is_empty() && !choices.contains(name) {
                choices.push(name.clone());
            }
        }
        choices
    }

    /// `imex_mode_kind` (`IMEXHelpers.cpp:326-343`) of the plate's effective mode; Primary when
    /// `is_imex` is off or the active tools cannot be resolved (`PartPlate.cpp:2676-2678`).
    pub fn plate_imex_kind(&self, plate: usize) -> Result<&'static str, SliceError> {
        let printer = &self.project.settings().printer.gcode;
        if !printer.is_imex.0 {
            return Ok("primary");
        }
        let mode = self.plate_effective_imex_mode(plate)?;
        if mode == IMEX_PRIMARY_MODE {
            return Ok("primary");
        }
        let tools = find_active_tools(
            &printer.imex_mode_names.0,
            &printer.imex_mode_active_tools.0,
            &mode,
        );
        if tools.is_empty() || imex_primary_tool_for_mode(&tools) < 0 {
            return Ok("primary");
        }
        Ok(imex_mode_kind(&tools).as_str())
    }

    /// `PartPlate::has_imex_multimaterial_conflict` (`PartPlate.cpp:1267-1324`): the effective
    /// mode, the unexpanded plate filament list and the shared `Print::validate` rule.
    pub fn plate_imex_conflict(&self, plate: usize) -> Result<bool, SliceError> {
        let printer = &self.project.settings().printer.gcode;
        if !printer.is_imex.0 {
            return Ok(false);
        }
        let mode = self.plate_effective_imex_mode(plate)?;
        if mode == IMEX_PRIMARY_MODE {
            return Ok(false);
        }
        let config = DynamicPrintConfig::new(self.project.settings())?;
        // `get_extruders` reads the plate's cached `instance_outside_set`; `set_imex_mode`
        // (`PartPlate.cpp:489-499`) invalidates zones but not that cache, so the filament
        // roster is the plate's contents, not what the new zones would exclude.
        let zones = vec![Default::default(); self.plates.plates.len()];
        let used = self.plates.plate_extruders_with(
            plate,
            (&self.project, &config, &zones),
            true,
            false,
        )?;
        let used: Vec<usize> = used
            .into_iter()
            .filter(|&slot| slot > 0)
            .map(|slot| (slot - 1) as usize)
            .collect();
        let mixed = self
            .project
            .documents()
            .project_settings_raw
            .get("filament_is_mixed");
        Ok(
            crate::print::validate::imex::has_imex_multimaterial_conflict(
                printer, mixed, &used, &mode,
            ),
        )
    }
}
