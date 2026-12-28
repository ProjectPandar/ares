use super::InitialFilaments;
use super::remap::as_value;
use crate::project_slice::gcode_emit::value;

impl InitialFilaments {
    pub(in crate::project_slice::gcode_emit) fn insert(&self, config: &mut value::Config) {
        for name in ["initial_nozzle_id", "current_nozzle_id"] {
            config.insert(name, value::Value::Integer(self.initial_nozzle));
        }
        // GCode.cpp:3759-3769: persistent parser state at print start.
        for (name, id) in [
            ("current_extruder", self.initial as i64),
            ("current_hotend", i64::from(self.initial_hotend)),
            ("current_filament_id", self.initial as i64),
            ("current_extruder_id", self.extruder_id(self.initial)),
            ("initial_filament_id", self.initial as i64),
            ("initial_no_support_filament_id", self.non_support as i64),
            (
                "bed_temperature_initial_layer_single",
                i64::from(self.initial_bed_temperature),
            ),
            ("total_toolchanges", self.total_toolchanges as i64),
        ] {
            config.insert(name, value::Value::Integer(id));
        }
        config.insert(
            "max_additional_fan",
            value::Value::number(self.max_additional_fan()),
        );
        if let Some(used) = &self.used_extruders {
            config.insert("is_extruder_used", used.clone());
        }
        config.insert(
            "has_tpu_in_first_layer",
            value::Value::option_bool(self.has_tpu_in_first_layer),
        );
        config.insert(
            "is_all_bbl_filament",
            value::Value::option_bool(self.is_all_bbl_filament),
        );
        config.insert(
            "nozzle_diameter_at_nozzle_id",
            value::Value::List(
                self.nozzle_diameters
                    .iter()
                    .copied()
                    .map(value::Value::Number)
                    .collect(),
            ),
        );
        config.insert(
            "nozzle_volume_types",
            value::Value::List(
                self.nozzle_volume_types
                    .iter()
                    .map(|name| value::Value::String((*name).to_owned()))
                    .collect(),
            ),
        );
        for (name, id) in [
            ("initial_tool", self.initial),
            ("initial_extruder", self.initial),
            ("initial_no_support_tool", self.non_support),
            ("initial_no_support_extruder", self.non_support),
        ] {
            config.insert(name, value::Value::Integer(id as i64));
        }
        config.insert(
            "initial_no_support_hotend",
            value::Value::Integer(i64::from(self.non_support_hotend)),
        );
        for name in ["first_tools", "first_filaments"] {
            config.insert(name, as_value(&self.first));
        }
        for name in ["first_non_support_tools", "first_non_support_filaments"] {
            config.insert(name, as_value(&self.first_non_support));
        }
        config.insert(
            "first_non_support_hotend",
            as_value(&self.first_non_support_hotends),
        );
    }
}
