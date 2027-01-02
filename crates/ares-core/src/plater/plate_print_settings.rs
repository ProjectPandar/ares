//! Plate Settings window's own bed type and print sequence
//! (`PartPlate::set_bed_type` / `PartPlate::set_print_seq`, `PartPlate.cpp:286-358`).

use super::PlaterSession;
use crate::{ConfigOverrides, ProcessPrintSequence, Project, ProjectBedType, SliceError};

fn global_bed_type(project: &Project, overrides: &ConfigOverrides) -> ProjectBedType {
    if let Some([token]) = overrides.tokens("curr_bed_type")
        && let Ok(json) = crate::decode_config_value_by_key("curr_bed_type", token)
        && let Ok(value) = serde_json::from_str::<ProjectBedType>(&json)
    {
        return value;
    }
    project.settings().project.print.curr_bed_type
}

fn global_print_sequence(project: &Project, overrides: &ConfigOverrides) -> ProcessPrintSequence {
    if let Some([token]) = overrides.tokens("print_sequence")
        && let Ok(json) = crate::decode_config_value_by_key("print_sequence", token)
        && let Ok(value) = serde_json::from_str::<ProcessPrintSequence>(&json)
    {
        return value;
    }
    project.settings().process.print.print_sequence
}

impl PlaterSession {
    /// The dialog's OK (`Plater.cpp:23296-23334`): writes the plate's own `bed_type` and
    /// `print_sequence`; `None` is "Same as Global" and erases the key. Returns whether either
    /// REAL value (the plate's, else the project's / process's) changed, which drops only this
    /// plate's slice result (`PartPlate.cpp:286-358`). It takes no snapshot.
    pub fn set_plate_print_settings(
        &mut self,
        plate: usize,
        bed_type: Option<ProjectBedType>,
        sequence: Option<ProcessPrintSequence>,
    ) -> Result<bool, SliceError> {
        if plate >= self.plates.plates.len() {
            return Err(SliceError::InvalidInput(format!(
                "there is no plate {plate}"
            )));
        }
        let bed_type = bed_type.filter(|bed| !matches!(bed, ProjectBedType::DefaultPlate));
        let global_bed = global_bed_type(&self.project, &self.global_process_overrides);
        let global_sequence = global_print_sequence(&self.project, &self.global_process_overrides);
        let item = &self.plates.plates[plate];
        let changed = item.bed_type.unwrap_or(global_bed) != bed_type.unwrap_or(global_bed)
            || item.print_sequence.unwrap_or(global_sequence)
                != sequence.unwrap_or(global_sequence);
        self.plates.plates[plate].bed_type = bed_type;
        self.plates.plates[plate].print_sequence = sequence;
        Ok(changed)
    }
}
