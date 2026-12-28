//! Persistent project-config edits of `Plater::calib_temp`
//! (`Plater.cpp:17395-17560`): printer/filament/process keys written into
//! the project settings raw map so they survive save, not slice overrides.

use super::Project;
use crate::SliceError;
use crate::options::{OrcaBool, OrcaFloat, OrcaInt, OrcaInts};
use crate::project::raw_settings::RawConfigValue;

fn scalar_token(key: &str, value: serde_json::Value) -> Result<String, SliceError> {
    crate::options::encode_config_value_by_key(key, &value.to_string())
        .map_err(SliceError::InvalidInput)
}

impl Project {
    /// `Plater::calib_temp` upright setting writes (`Plater.cpp:17454-17496`):
    /// printer `resonance_avoidance = false`; every filament temperature slot
    /// set to the start temperature; `enable_wrapping_detection = false`; and
    /// when resizing, `initial_layer_print_height = nozzle / 2`.
    pub(crate) fn apply_temperature_calibration_settings(
        &mut self,
        start_temp: i32,
        nozzle_diameter: f64,
        resize: bool,
    ) -> Result<(), SliceError> {
        self.settings.printer.machine.resonance_avoidance = OrcaBool(false);
        self.documents.project_settings_raw.insert(
            "resonance_avoidance".to_owned(),
            RawConfigValue::Text(scalar_token("resonance_avoidance", false.into())?),
        );

        let initial_count = self
            .settings
            .filament
            .print
            .nozzle_temperature_initial_layer
            .0
            .len();
        let temperature_count = self.settings.filament.print.nozzle_temperature.0.len();
        self.settings
            .filament
            .print
            .nozzle_temperature_initial_layer = OrcaInts(vec![OrcaInt(start_temp); initial_count]);
        self.settings.filament.print.nozzle_temperature =
            OrcaInts(vec![OrcaInt(start_temp); temperature_count]);
        for (key, count) in [
            ("nozzle_temperature_initial_layer", initial_count),
            ("nozzle_temperature", temperature_count),
        ] {
            let values =
                std::iter::repeat_n(RawConfigValue::Text(start_temp.to_string()), count).collect();
            self.documents
                .project_settings_raw
                .insert(key.to_owned(), RawConfigValue::List(values));
        }

        self.settings.process.gcode.enable_wrapping_detection = OrcaBool(false);
        self.documents.project_settings_raw.insert(
            "enable_wrapping_detection".to_owned(),
            RawConfigValue::Text(scalar_token("enable_wrapping_detection", false.into())?),
        );
        if resize {
            let height = nozzle_diameter / 2.0;
            self.settings.process.print.initial_layer_print_height = OrcaFloat(height);
            self.documents.project_settings_raw.insert(
                "initial_layer_print_height".to_owned(),
                RawConfigValue::Text(scalar_token(
                    "initial_layer_print_height",
                    serde_json::json!(height),
                )?),
            );
        }
        Ok(())
    }
}

impl Project {
    fn set_single_filament_temperature(&mut self, temperature: i32) {
        let values = OrcaInts(vec![OrcaInt(temperature)]);
        self.settings
            .filament
            .print
            .nozzle_temperature_initial_layer = values.clone();
        self.settings.filament.print.nozzle_temperature = values;
        for key in ["nozzle_temperature_initial_layer", "nozzle_temperature"] {
            self.documents.project_settings_raw.insert(
                key.to_owned(),
                RawConfigValue::List(vec![RawConfigValue::Text(temperature.to_string())]),
            );
        }
    }

    /// `_calib_temp_belt_sectioned` (`Plater.cpp:17689-17725`): printer/filament/process
    /// settings of the belt Standard temperature tower.
    pub(crate) fn apply_belt_sectioned_calibration_settings(
        &mut self,
        start_temp: i32,
        nozzle_diameter: f64,
    ) -> Result<(), SliceError> {
        self.settings.printer.machine.resonance_avoidance = OrcaBool(false);
        self.documents.project_settings_raw.insert(
            "resonance_avoidance".to_owned(),
            RawConfigValue::Text(scalar_token("resonance_avoidance", false.into())?),
        );
        self.set_single_filament_temperature(start_temp);
        self.settings.process.gcode.enable_wrapping_detection = OrcaBool(false);
        self.documents.project_settings_raw.insert(
            "enable_wrapping_detection".to_owned(),
            RawConfigValue::Text(scalar_token("enable_wrapping_detection", false.into())?),
        );
        let height = nozzle_diameter / 2.0;
        self.settings.process.print.initial_layer_print_height = OrcaFloat(height);
        self.documents.project_settings_raw.insert(
            "initial_layer_print_height".to_owned(),
            RawConfigValue::Text(scalar_token(
                "initial_layer_print_height",
                serde_json::json!(height),
            )?),
        );
        self.settings.process.print.skirt_loops = OrcaInt(0);
        self.documents.project_settings_raw.insert(
            "skirt_loops".to_owned(),
            RawConfigValue::Text("0".to_owned()),
        );
        Ok(())
    }

    /// The belt Overhang branch (`Plater.cpp:17487-17510`): filament temperatures reset to
    /// a one-value vector holding the first temperature, printer resonance avoidance off.
    pub(crate) fn apply_belt_overhang_calibration_settings(
        &mut self,
        first_temp: i32,
    ) -> Result<(), SliceError> {
        self.settings.printer.machine.resonance_avoidance = OrcaBool(false);
        self.documents.project_settings_raw.insert(
            "resonance_avoidance".to_owned(),
            RawConfigValue::Text(scalar_token("resonance_avoidance", false.into())?),
        );
        self.set_single_filament_temperature(first_temp);
        Ok(())
    }

    pub(crate) fn rename_object(&mut self, object: usize, name: &str) {
        self.objects[object].name = name.to_owned();
    }
}
