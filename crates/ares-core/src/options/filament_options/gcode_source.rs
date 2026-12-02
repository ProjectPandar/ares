pub(crate) mod wire;

use std::fmt;

use serde::{Deserialize, Deserializer, de::Visitor};

use crate::SliceError;

use super::super::{
    CsvTable, Nullable, OrcaBool, OrcaBools, OrcaFloat, OrcaFloats, OrcaInt, OrcaInts, OrcaStrings,
    RammingParameters, SpaceTuple, VariantStride,
    option_group::{
        apply_variant_slots, declare_option_group, exact_variant_vectors_equal,
        normalize_present_variant_vector, normalize_root_variant_vector,
        nullable_float_variant_vectors_equal,
    },
};

macro_rules! normalize_root_profile_fields {
    ($target:expr, $defaults:expr, $count:expr, $reset:expr; $($field:ident => $key:literal),+ $(,)?) => {
        $(normalize_root_variant_vector(
            &mut $target.$field,
            &$defaults.$field,
            $count,
            $key,
            $reset,
        )?;)+
    };
}
macro_rules! normalize_present_profile_fields {
    ($target:expr, $count:expr; $($field:ident => $key:literal),+ $(,)?) => {
        $(if let Some(values) = $target.$field.as_mut() {
            normalize_present_variant_vector(values, $count, $key)?;
        })+
    };
}
macro_rules! apply_nullable_profile_fields {
    ($target:expr, $mapping:expr, $equal:expr; $($field:ident => $key:literal),+ $(,)?) => {
        $(if let Some(child) = $field {
            apply_variant_slots(
                &mut $target.$field,
                &child,
                $mapping,
                $key,
                ($equal, |value| matches!(value, Nullable::Value(_))),
            )?;
        })+
    };
}
macro_rules! apply_wrapped_profile_fields {
    ($target:expr, $mapping:expr; $($field:ident => $key:literal),+ $(,)?) => {
        $(if let Some(child) = $field {
            apply_variant_slots(
                &mut $target.$field.0,
                &child.0,
                $mapping,
                $key,
                (exact_variant_vectors_equal, |_| true),
            )?;
        })+
    };
}
declare_option_group! {
    append pub struct FilamentGCodeSourceOptions, FilamentGCodeSourceOptionsBuilder {
        filament_end_gcode => "filament_end_gcode": OrcaStrings = strings(&[" "]),
        filament_flow_ratio => "filament_flow_ratio": Vec<Nullable<OrcaFloat>> = nullable_floats(&[1.0]),
        enable_pressure_advance => "enable_pressure_advance": OrcaBools = bools(&[false]),
        pressure_advance => "pressure_advance": OrcaFloats = floats(&[0.02]),
        adaptive_pressure_advance => "adaptive_pressure_advance": OrcaBools = bools(&[false]),
        adaptive_pressure_advance_overhangs => "adaptive_pressure_advance_overhangs": OrcaBools = bools(&[false]),
        adaptive_pressure_advance_model => "adaptive_pressure_advance_model": CsvTable = csv_table(&["0,0,0\n0,0,0"]),
        adaptive_pressure_advance_bridges => "adaptive_pressure_advance_bridges": OrcaFloats = floats(&[0.0]),
        filament_diameter => "filament_diameter": OrcaFloats = floats(&[1.75]),
        filament_adaptive_volumetric_speed => "filament_adaptive_volumetric_speed": Vec<Nullable<OrcaBool>> = nullable_bools(&[false]),
        volumetric_speed_coefficients => "volumetric_speed_coefficients": SpaceTuple = space_tuple(&[""]),
        filament_adhesiveness_category => "filament_adhesiveness_category": OrcaInts = ints(&[0]),
        filament_density => "filament_density": OrcaFloats = floats(&[0.0]),
        filament_type => "filament_type": OrcaStrings = strings(&["PLA"]),
        filament_soluble => "filament_soluble": OrcaBools = bools(&[false]),
        filament_colour => "filament_colour": OrcaStrings = strings(&["#F2754E"]),
        filament_vendor => "filament_vendor": OrcaStrings = strings(&["(Undefined)"]),
        filament_is_support => "filament_is_support": OrcaBools = bools(&[false]),
        filament_printable => "filament_printable": OrcaInts = ints(&[3]),
        filament_change_length => "filament_change_length": OrcaFloats = floats(&[10.0]),
        filament_cost => "filament_cost": OrcaFloats = floats(&[0.0]),
        default_filament_colour => "default_filament_colour": OrcaStrings = strings(&[""]),
        temperature_vitrification => "temperature_vitrification": OrcaInts = ints(&[100]),
        filament_max_volumetric_speed => "filament_max_volumetric_speed": OrcaFloats = floats(&[2.0]),
        required_nozzle_hrc => "required_nozzle_HRC": OrcaInts = ints(&[0]),
        filament_extruder_variant => "filament_extruder_variant": VariantStride = variant_stride(&["Direct Drive Standard"]),
        filament_flush_volumetric_speed => "filament_flush_volumetric_speed": Vec<Nullable<OrcaFloat>> = nullable_floats(&[0.0]),
        filament_flush_temp => "filament_flush_temp": Vec<Nullable<OrcaInt>> = nullable_ints(&[0]),
        filament_flush_temp_fast => "filament_flush_temp_fast": Vec<Nullable<OrcaInt>> = nullable_ints(&[0]),
        filament_pre_cooling_temperature => "filament_pre_cooling_temperature": Vec<Nullable<OrcaInt>> = nullable_ints(&[0]),
        filament_pre_cooling_temperature_nc => "filament_pre_cooling_temperature_nc": Vec<Nullable<OrcaInt>> = nullable_ints(&[0]),
        filament_preheat_temperature_delta => "filament_preheat_temperature_delta": Vec<Nullable<OrcaFloat>> = nullable_floats(&[0.0]),
        filament_prime_volume => "filament_prime_volume": OrcaFloats = floats(&[45.0]),
        filament_ramming_travel_time => "filament_ramming_travel_time": Vec<Nullable<OrcaFloat>> = nullable_floats(&[0.0]),
        filament_ramming_travel_time_nc => "filament_ramming_travel_time_nc": Vec<Nullable<OrcaFloat>> = nullable_floats(&[0.0]),
        filament_ramming_volumetric_speed => "filament_ramming_volumetric_speed": Vec<Nullable<OrcaFloat>> = nullable_floats(&[-1.0]),
        filament_ramming_volumetric_speed_nc => "filament_ramming_volumetric_speed_nc": Vec<Nullable<OrcaFloat>> = nullable_floats(&[-1.0]),
        filament_retract_length_nc => "filament_retract_length_nc": Vec<Nullable<OrcaFloat>> = nullable_floats(&[10.0]),
        retraction_distances_when_ec => "retraction_distances_when_ec": Vec<Nullable<OrcaFloat>> = nullable_floats(&[10.0]),
        long_retractions_when_ec => "long_retractions_when_ec": Vec<Nullable<OrcaBool>> = nullable_bools(&[false]),
        filament_start_gcode => "filament_start_gcode": OrcaStrings = strings(&[" "]),
        filament_change_extrusion_role_gcode => "filament_change_extrusion_role_gcode": OrcaStrings = strings(&[""]),
        filament_loading_speed => "filament_loading_speed": OrcaFloats = floats(&[28.0]),
        filament_loading_speed_start => "filament_loading_speed_start": OrcaFloats = floats(&[3.0]),
        filament_unloading_speed => "filament_unloading_speed": OrcaFloats = floats(&[90.0]),
        filament_unloading_speed_start => "filament_unloading_speed_start": OrcaFloats = floats(&[100.0]),
        filament_toolchange_delay => "filament_toolchange_delay": OrcaFloats = floats(&[0.0]),
        filament_cooling_moves => "filament_cooling_moves": OrcaInts = ints(&[4]),
        filament_cooling_initial_speed => "filament_cooling_initial_speed": OrcaFloats = floats(&[2.2]),
        filament_minimal_purge_on_wipe_tower => "filament_minimal_purge_on_wipe_tower": OrcaFloats = floats(&[15.0]),
        filament_cooling_before_tower => "filament_cooling_before_tower": Vec<Nullable<OrcaFloat>> = nullable_floats(&[10.0]),
        filament_tower_interface_pre_extrusion_dist => "filament_tower_interface_pre_extrusion_dist": OrcaFloats = floats(&[10.0]),
        filament_tower_interface_pre_extrusion_length => "filament_tower_interface_pre_extrusion_length": OrcaFloats = floats(&[0.0]),
        filament_tower_ironing_area => "filament_tower_ironing_area": OrcaFloats = floats(&[4.0]),
        filament_tower_interface_purge_volume => "filament_tower_interface_purge_volume": OrcaFloats = floats(&[20.0]),
        filament_tower_interface_print_temp => "filament_tower_interface_print_temp": OrcaInts = ints(&[-1]),
        filament_cooling_final_speed => "filament_cooling_final_speed": OrcaFloats = floats(&[3.4]),
        filament_ramming_parameters => "filament_ramming_parameters": RammingParameters = ramming_parameters(&[concat!(
            "120 100 6.6 6.8 7.2 7.6 7.9 8.2 8.7 9.4 9.9 10.0|",
            " 0.05 6.6 0.45 6.8 0.95 7.8 1.45 8.3 1.95 9.7 2.45 10",
            " 2.95 7.6 3.45 7.6 3.95 7.6 4.45 7.6 4.95 7.6"
        )]),
        filament_multitool_ramming => "filament_multitool_ramming": OrcaBools = bools(&[false]),
        filament_multitool_ramming_volume => "filament_multitool_ramming_volume": OrcaFloats = floats(&[10.0]),
        filament_multitool_ramming_flow => "filament_multitool_ramming_flow": OrcaFloats = floats(&[10.0]),
        filament_stamping_loading_speed => "filament_stamping_loading_speed": OrcaFloats = floats(&[0.0]),
        filament_stamping_distance => "filament_stamping_distance": OrcaFloats = floats(&[0.0]),
    }
}

impl FilamentGCodeSourceOptions {
    pub const DECLARATION_ORDER: [&'static str; 63] = [
        "filament_end_gcode",
        "filament_flow_ratio",
        "enable_pressure_advance",
        "pressure_advance",
        "adaptive_pressure_advance",
        "adaptive_pressure_advance_overhangs",
        "adaptive_pressure_advance_model",
        "adaptive_pressure_advance_bridges",
        "filament_diameter",
        "filament_adaptive_volumetric_speed",
        "volumetric_speed_coefficients",
        "filament_adhesiveness_category",
        "filament_density",
        "filament_type",
        "filament_soluble",
        "filament_colour",
        "filament_vendor",
        "filament_is_support",
        "filament_printable",
        "filament_change_length",
        "filament_cost",
        "default_filament_colour",
        "temperature_vitrification",
        "filament_max_volumetric_speed",
        "required_nozzle_HRC",
        "filament_extruder_variant",
        "filament_flush_volumetric_speed",
        "filament_flush_temp",
        "filament_flush_temp_fast",
        "filament_pre_cooling_temperature",
        "filament_pre_cooling_temperature_nc",
        "filament_preheat_temperature_delta",
        "filament_prime_volume",
        "filament_ramming_travel_time",
        "filament_ramming_travel_time_nc",
        "filament_ramming_volumetric_speed",
        "filament_ramming_volumetric_speed_nc",
        "filament_retract_length_nc",
        "retraction_distances_when_ec",
        "long_retractions_when_ec",
        "filament_start_gcode",
        "filament_change_extrusion_role_gcode",
        "filament_loading_speed",
        "filament_loading_speed_start",
        "filament_unloading_speed",
        "filament_unloading_speed_start",
        "filament_toolchange_delay",
        "filament_cooling_moves",
        "filament_cooling_initial_speed",
        "filament_minimal_purge_on_wipe_tower",
        "filament_cooling_before_tower",
        "filament_tower_interface_pre_extrusion_dist",
        "filament_tower_interface_pre_extrusion_length",
        "filament_tower_ironing_area",
        "filament_tower_interface_purge_volume",
        "filament_tower_interface_print_temp",
        "filament_cooling_final_speed",
        "filament_ramming_parameters",
        "filament_multitool_ramming",
        "filament_multitool_ramming_volume",
        "filament_multitool_ramming_flow",
        "filament_stamping_loading_speed",
        "filament_stamping_distance",
    ];

    pub(super) fn normalize_profile_root(
        &mut self,
        defaults: &Self,
        count: usize,
    ) -> Result<(), SliceError> {
        normalize_root_profile_fields!(self, defaults, count, |_| false;
            filament_extruder_variant => "filament_extruder_variant",
            volumetric_speed_coefficients => "volumetric_speed_coefficients",
        );
        normalize_root_profile_fields!(self, defaults, count, |values| values.is_empty();
            filament_max_volumetric_speed => "filament_max_volumetric_speed",
        );
        normalize_root_profile_fields!(self, defaults, count, |values| {
            values.iter().all(|value| matches!(value, Nullable::Nil))
        };
            filament_flow_ratio => "filament_flow_ratio",
            long_retractions_when_ec => "long_retractions_when_ec",
            retraction_distances_when_ec => "retraction_distances_when_ec",
            filament_flush_volumetric_speed => "filament_flush_volumetric_speed",
            filament_flush_temp => "filament_flush_temp",
            filament_flush_temp_fast => "filament_flush_temp_fast",
            filament_pre_cooling_temperature => "filament_pre_cooling_temperature",
            filament_pre_cooling_temperature_nc => "filament_pre_cooling_temperature_nc",
            filament_cooling_before_tower => "filament_cooling_before_tower",
            filament_adaptive_volumetric_speed => "filament_adaptive_volumetric_speed",
        );
        Ok(())
    }
}

impl FilamentGCodeSourceOptionsBuilder {
    pub(super) fn profile_variant_count(&self) -> usize {
        self.filament_extruder_variant
            .as_ref()
            .map_or(1, |identity| identity.0.len())
    }
    pub(super) fn normalize_profile_child(&mut self, count: usize) -> Result<(), SliceError> {
        normalize_present_profile_fields!(self, count;
            filament_extruder_variant => "filament_extruder_variant",
            filament_flow_ratio => "filament_flow_ratio",
            filament_max_volumetric_speed => "filament_max_volumetric_speed",
            long_retractions_when_ec => "long_retractions_when_ec",
            retraction_distances_when_ec => "retraction_distances_when_ec",
            filament_flush_volumetric_speed => "filament_flush_volumetric_speed",
            filament_flush_temp => "filament_flush_temp",
            filament_flush_temp_fast => "filament_flush_temp_fast",
            filament_pre_cooling_temperature => "filament_pre_cooling_temperature",
            filament_pre_cooling_temperature_nc => "filament_pre_cooling_temperature_nc",
            filament_cooling_before_tower => "filament_cooling_before_tower",
            volumetric_speed_coefficients => "volumetric_speed_coefficients",
            filament_adaptive_volumetric_speed => "filament_adaptive_volumetric_speed",
        );
        Ok(())
    }
    pub(super) fn take_profile_identity(&mut self) -> Option<VariantStride> {
        self.filament_extruder_variant.take()
    }
    pub(super) fn apply_profile_child(
        mut self,
        target: &mut FilamentGCodeSourceOptions,
        mapping: &[Option<usize>],
    ) -> Result<(), SliceError> {
        let _ = self.filament_extruder_variant.take();
        let filament_flow_ratio = self.filament_flow_ratio.take();
        let filament_max_volumetric_speed = self.filament_max_volumetric_speed.take();
        let long_retractions_when_ec = self.long_retractions_when_ec.take();
        let retraction_distances_when_ec = self.retraction_distances_when_ec.take();
        let filament_flush_volumetric_speed = self.filament_flush_volumetric_speed.take();
        let filament_flush_temp = self.filament_flush_temp.take();
        let filament_flush_temp_fast = self.filament_flush_temp_fast.take();
        let filament_pre_cooling_temperature = self.filament_pre_cooling_temperature.take();
        let filament_pre_cooling_temperature_nc = self.filament_pre_cooling_temperature_nc.take();
        let filament_cooling_before_tower = self.filament_cooling_before_tower.take();
        let volumetric_speed_coefficients = self.volumetric_speed_coefficients.take();
        let filament_adaptive_volumetric_speed = self.filament_adaptive_volumetric_speed.take();
        self.apply_present(target);
        apply_nullable_profile_fields!(target, mapping, nullable_float_variant_vectors_equal;
            filament_flow_ratio => "filament_flow_ratio",
            retraction_distances_when_ec => "retraction_distances_when_ec",
            filament_flush_volumetric_speed => "filament_flush_volumetric_speed",
            filament_cooling_before_tower => "filament_cooling_before_tower",
        );
        apply_nullable_profile_fields!(target, mapping, exact_variant_vectors_equal;
            long_retractions_when_ec => "long_retractions_when_ec",
            filament_flush_temp => "filament_flush_temp",
            filament_flush_temp_fast => "filament_flush_temp_fast",
            filament_pre_cooling_temperature => "filament_pre_cooling_temperature",
            filament_pre_cooling_temperature_nc => "filament_pre_cooling_temperature_nc",
            filament_adaptive_volumetric_speed => "filament_adaptive_volumetric_speed",
        );
        apply_wrapped_profile_fields!(target, mapping;
            filament_max_volumetric_speed => "filament_max_volumetric_speed",
            volumetric_speed_coefficients => "volumetric_speed_coefficients",
        );
        Ok(())
    }
}

impl Default for FilamentGCodeSourceOptions {
    fn default() -> Self {
        FilamentGCodeSourceOptionsBuilder::default().resolve()
    }
}

impl<'de> Deserialize<'de> for FilamentGCodeSourceOptions {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(GCodeSourceVisitor)
    }
}

struct GCodeSourceVisitor;

impl<'de> Visitor<'de> for GCodeSourceVisitor {
    type Value = FilamentGCodeSourceOptions;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Orca GCodeConfig filament options")
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        let mut builder = FilamentGCodeSourceOptionsBuilder::default();
        while let Some(key) = map.next_key::<String>()? {
            if !builder.deserialize_known_field(&key, &mut map)? {
                return Err(serde::de::Error::unknown_field(
                    &key,
                    &FilamentGCodeSourceOptions::DECLARATION_ORDER,
                ));
            }
        }
        Ok(builder.resolve())
    }
}

fn bools(values: &[bool]) -> OrcaBools {
    OrcaBools(values.iter().copied().map(OrcaBool).collect())
}

fn floats(values: &[f64]) -> OrcaFloats {
    OrcaFloats(values.iter().copied().map(OrcaFloat).collect())
}

fn ints(values: &[i32]) -> OrcaInts {
    OrcaInts(values.iter().copied().map(OrcaInt).collect())
}

fn strings(values: &[&str]) -> OrcaStrings {
    OrcaStrings(raw_strings(values))
}

fn csv_table(values: &[&str]) -> CsvTable {
    CsvTable(raw_strings(values))
}

fn variant_stride(values: &[&str]) -> VariantStride {
    VariantStride(raw_strings(values))
}

fn ramming_parameters(values: &[&str]) -> RammingParameters {
    RammingParameters(raw_strings(values))
}

fn space_tuple(values: &[&str]) -> SpaceTuple {
    SpaceTuple(raw_strings(values))
}

fn raw_strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn nullable_bools(values: &[bool]) -> Vec<Nullable<OrcaBool>> {
    values
        .iter()
        .copied()
        .map(|value| Nullable::Value(OrcaBool(value)))
        .collect()
}

fn nullable_floats(values: &[f64]) -> Vec<Nullable<OrcaFloat>> {
    values
        .iter()
        .copied()
        .map(|value| Nullable::Value(OrcaFloat(value)))
        .collect()
}

fn nullable_ints(values: &[i32]) -> Vec<Nullable<OrcaInt>> {
    values
        .iter()
        .copied()
        .map(|value| Nullable::Value(OrcaInt(value)))
        .collect()
}
