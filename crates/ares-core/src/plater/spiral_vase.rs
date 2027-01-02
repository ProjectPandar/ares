//! Spiral-vase plate/object settings (`PartPlate.cpp:423-440,575-596,4904-4938,
//! 7273-7305,7327-7364`; `ConfigManipulation.cpp:1449-1467`).

use std::collections::BTreeSet;

use serde_json::Value;

use super::PlaterSession;
use super::plate_list::InstanceKey;
use super::session::Model;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{ConfigOverrides, PrinterStructure, Project, SliceError};

/// `PartPlate::set_vase_mode_related_object_config` (`PartPlate.cpp:4904-4938`).
const NEW_CONF: [(&str, &str); 8] = [
    ("wall_loops", "1"),
    ("top_shell_layers", "0"),
    ("sparse_infill_density", "0"),
    ("enable_support", "0"),
    ("enforce_support_layers", "0"),
    ("detect_thin_wall", "0"),
    ("timelapse_type", "0"),
    ("overhang_reverse", "0"),
];

const NOTICE: &str = concat!(
    "Spiral mode only works when wall loops is 1, support is disabled, ",
    "clumping detection by probing is disabled, top shell layers is 0, ",
    "sparse infill density is 0 and timelapse type is traditional."
);
const NOTICE_I3: &str = " But machines with I3 structure will not generate timelapse videos.";

/// A plate's own `spiral_mode` choice, as the Plate Settings dialog shows it
/// (`PlateSettingsDialog.cpp:455-459,629-640`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlateSpiralModeChoice {
    SameAsGlobal,
    Enable,
    Disable,
}

/// The plate's own choice, the effective mode (own key, else global process config;
/// `PartPlate.cpp:423-440`) and the notice text for the dialog.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlateSpiralMode {
    pub choice: PlateSpiralModeChoice,
    pub effective: bool,
    pub notice: String,
}

/// One moved-object notice (`show_spiral_mode_settings_dialog(true)`; `ConfigManipulation.cpp:1449-1467`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SpiralVaseNotice {
    pub object_id: u32,
    pub object_index: usize,
    pub object_name: String,
    pub text: String,
}

fn decoded(key: &str, raw: &str) -> Option<Value> {
    let json = crate::decode_config_value_by_key(key, raw).ok()?;
    serde_json::from_str(&json).ok()
}

fn target_value(key: &str, token: &str) -> Value {
    decoded(key, token).expect("new spiral-vase config value decodes")
}

fn object_value(project: &Project, object: usize, key: &str) -> Option<Value> {
    project
        .object_config(object)
        .get(key)
        .and_then(|raw| decoded(key, raw))
}

/// The 8-key lambda (`PartPlate.cpp:7327-7334`); `overhang_reverse` is ignored here.
pub(super) fn compatible(project: &Project, object: usize) -> bool {
    let target = |key: &str| {
        let token = NEW_CONF
            .iter()
            .find(|(name, _)| *name == key)
            .expect("lambda key")
            .1;
        target_value(key, token)
    };
    object_value(project, object, "wall_loops") == Some(target("wall_loops"))
        && object_value(project, object, "top_shell_layers") == Some(target("top_shell_layers"))
        && object_value(project, object, "sparse_infill_density")
            == Some(target("sparse_infill_density"))
        && object_value(project, object, "enable_support") == Some(target("enable_support"))
        && object_value(project, object, "enforce_support_layers")
            == Some(target("enforce_support_layers"))
        // Native reads this coEnum through opt_bool and crashes on a null ConfigOptionBool; Ares treats ensure_all as true (ARD-0125).
        && object_value(project, object, "ensure_vertical_shell_thickness")
            == Some(serde_json::json!("ensure_all"))
        && object_value(project, object, "detect_thin_wall") == Some(target("detect_thin_wall"))
        && object_value(project, object, "timelapse_type") == Some(target("timelapse_type"))
}

fn global_process_config(project: &Project, overrides: &ConfigOverrides) -> DynamicPrintConfig {
    let mut config = DynamicPrintConfig::new(project.settings()).expect("project settings config");
    for (key, _) in NEW_CONF {
        if let Some([token]) = overrides.tokens(key) {
            config
                .set_deserialize_strict(key, token)
                .expect("validated process override");
        }
    }
    config
}

/// `PartPlate::set_vase_mode_related_object_config` (`PartPlate.cpp:4904-4938`): write each key
/// whose value differs from the edited global process config or from the object's own config.
fn apply_config(
    project: &mut Project,
    object: usize,
    overrides: &ConfigOverrides,
) -> Result<(), SliceError> {
    let global = global_process_config(project, overrides);
    let object_config = project.object_config(object);
    let mut write = Vec::new();
    for (key, token) in NEW_CONF {
        let target = target_value(key, token);
        let global_matches =
            global.token(key).and_then(|raw| decoded(key, raw)) == Some(target.clone());
        let object_has = object_config.contains_key(key);
        let object_matches =
            object_has && object_config.get(key).and_then(|raw| decoded(key, raw)) == Some(target);
        if !global_matches || (object_has && !object_matches) {
            write.push((key, token));
        }
    }
    for (key, token) in write {
        project.set_object_config(object, key, token)?;
    }
    Ok(())
}

fn global_spiral_mode(project: &Project, overrides: &ConfigOverrides) -> bool {
    if let Some([token]) = overrides.tokens("spiral_mode") {
        return crate::decode_config_value_by_key("spiral_mode", token)
            .ok()
            .and_then(|json| serde_json::from_str::<bool>(&json).ok())
            .unwrap_or(false);
    }
    project.settings().process.print.spiral_mode.0
}

pub(super) fn notice_text(printer_structure: PrinterStructure) -> String {
    let mut text = NOTICE.to_owned();
    if printer_structure == PrinterStructure::I3 {
        text.push_str(NOTICE_I3);
    }
    text
}

impl PlaterSession {
    /// `SlicerContext`-free equivalent of the session's global process overrides used by slicing.
    pub fn set_global_process_overrides(&mut self, overrides: ConfigOverrides) {
        self.global_process_overrides = overrides;
    }

    /// The plate's own spiral-vase choice and effective mode (`PartPlate.cpp:423-440`).
    pub fn plate_spiral_mode(&self, plate: usize) -> Result<PlateSpiralMode, SliceError> {
        let item = self
            .plates
            .plates
            .get(plate)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no plate {plate}")))?;
        let choice = match item.spiral_mode {
            Some(true) => PlateSpiralModeChoice::Enable,
            Some(false) => PlateSpiralModeChoice::Disable,
            None => PlateSpiralModeChoice::SameAsGlobal,
        };
        let effective = item
            .spiral_mode
            .unwrap_or_else(|| global_spiral_mode(&self.project, &self.global_process_overrides));
        Ok(PlateSpiralMode {
            choice,
            effective,
            notice: notice_text(self.project.settings().printer.gcode.printer_structure),
        })
    }

    /// `PartPlate::set_spiral_vase_mode` (`PartPlate.cpp:575-596`): `Some(true)` enables (returning
    /// early when already effective), `Some(false)` disables, `None` erases the plate key.
    pub fn set_plate_spiral_mode(
        &mut self,
        plate: usize,
        value: Option<bool>,
    ) -> Result<bool, SliceError> {
        let current = self
            .plates
            .plates
            .get(plate)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no plate {plate}")))?
            .spiral_mode;
        let global = global_spiral_mode(&self.project, &self.global_process_overrides);
        match value {
            None => {
                let changed = current.is_some();
                self.plates.plates[plate].spiral_mode = None;
                Ok(changed)
            }
            Some(false) => {
                let changed = current != Some(false);
                self.plates.plates[plate].spiral_mode = Some(false);
                Ok(changed)
            }
            Some(true) => {
                if current.unwrap_or(global) {
                    return Ok(false);
                }
                self.plates.plates[plate].spiral_mode = Some(true);
                let objects: BTreeSet<usize> = self.plates.plates[plate]
                    .instances
                    .iter()
                    .map(|(object, _)| *object)
                    .collect();
                for object in objects {
                    apply_config(&mut self.project, object, &self.global_process_overrides)?;
                }
                Ok(true)
            }
        }
    }

    /// Applies the vase step after `PlateList::notify_instance_update` found a new plate.
    fn spiral_vase_on_new_plate(&mut self, plate: usize, key: InstanceKey, is_new: bool) {
        if self.plates.plates[plate].spiral_mode != Some(true) {
            return;
        }
        let object = key.0;
        if compatible(&self.project, object) {
            return;
        }
        apply_config(&mut self.project, object, &self.global_process_overrides)
            .expect("spiral vase object config is valid");
        if !is_new {
            let item = &self.project.objects()[object];
            self.spiral_vase_notices.push(SpiralVaseNotice {
                object_id: item.id(),
                object_index: object,
                object_name: item.name().to_owned(),
                text: notice_text(self.project.settings().printer.gcode.printer_structure),
            });
        }
    }

    /// `PartPlateList::notify_instance_update` (`PartPlate.cpp:7253-7385`) with the vase step.
    pub(super) fn notify_instance_update(
        &mut self,
        key: InstanceKey,
        is_new: bool,
    ) -> Result<(), crate::SliceError> {
        self.notify_instance_update_plate(key, is_new);
        self.plates.refresh_instances_outside(&self.project, &[key])
    }

    /// Plate assignment and vase setup for a batch of keys; the caller refreshes outside once.
    pub(super) fn notify_instance_update_plate(&mut self, key: InstanceKey, is_new: bool) {
        if let Some(plate) = self
            .plates
            .notify_instance_update(&Model(&mut self.project), key)
        {
            self.spiral_vase_on_new_plate(plate, key, is_new);
        }
    }

    /// Registers an instance without running the vase step (instances after the first of a new
    /// object; `GUI_ObjectList.cpp:4303` passes instance 0 only).
    pub(super) fn register_instance_update(&mut self, key: InstanceKey) {
        self.plates
            .notify_instance_update(&Model(&mut self.project), key);
    }

    /// Opening a project/import in the app: `load_from_3mf_structure` created the plates with
    /// their config and empty membership, then `load_model_objects` adds every object
    /// (`Plater.cpp:9867,10055,10440-10458`), so instance 0 is placed by position and a plate
    /// owning `spiral_mode=true` applies the vase settings silently (`PartPlate.cpp:7273-7305`).
    pub(super) fn apply_on_project_load(&mut self) {
        for object in 0..self.project.objects().len() {
            if self.project.objects()[object].instances().is_empty() {
                continue;
            }
            let key = (object, 0);
            let Some(plate) = self
                .plates
                .plate_at_position(&Model(&mut self.project), key)
            else {
                continue;
            };
            if self.plates.plates[plate].spiral_mode != Some(true)
                || compatible(&self.project, object)
            {
                continue;
            }
            apply_config(&mut self.project, object, &self.global_process_overrides)
                .expect("spiral vase object config is valid");
        }
    }

    /// Drains moved-object notices for the web layer (one per object and move).
    pub fn take_spiral_vase_notices(&mut self) -> Vec<SpiralVaseNotice> {
        std::mem::take(&mut self.spiral_vase_notices)
    }
}
