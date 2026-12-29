#![cfg_attr(not(test), allow(dead_code))]

use crate::options::{OrcaFloatOrPercentsNullable, OrcaPercentsNullable};

use std::collections::BTreeMap;

use crate::SliceError;

use super::super::{
    FloatOrPercent, OrcaBool, OrcaBoolsNullable, OrcaFloat, OrcaFloatsNullable, OrcaInt, OrcaInts,
    OrcaString, OrcaStrings, Percent, ProcessAdaptiveInfillGradient, ProcessAdaptiveInfillMode,
    ProcessCounterboreHoleBridging, ProcessEnsureVerticalShellThickness, ProcessFuzzySkinMode,
    ProcessFuzzySkinType, ProcessInfillPattern, ProcessIroningType, ProcessNoiseType,
    ProcessSeamScarfType, ProcessSurfaceFillOrder, ProcessTopSurfaceExpansionDirection,
    ProcessWallDirection, ProcessWallSequence, region_fields::region_option_fields,
};
use super::metadata::RegionMetadataCodec;
use crate::options::config_export::value::serialize_option;

fn deserialize_value<T>(key: &str, value: &str) -> Result<T, SliceError>
where
    T: RegionMetadataCodec,
{
    T::deserialize_metadata(value).map_err(|error| {
        SliceError::InvalidInput(format!("invalid Orca region option {key}: {error}"))
    })
}

macro_rules! declare_region_option_overrides {
    ($($field:ident => $key:literal: $ty:ty = $default:expr),* $(,)?) => {
        #[derive(Clone, Debug, Default, PartialEq)]
        pub struct RegionOptionOverrides {
            $(pub(crate) $field: Option<$ty>),*,
            pub(crate) top_surface_fill_order: Option<ProcessSurfaceFillOrder>,
            pub(crate) bottom_surface_fill_order: Option<ProcessSurfaceFillOrder>,
            pub(crate) center_of_surface_pattern: Option<crate::ProcessCenterOfSurfacePattern>,
            pub(crate) separated_infills: Option<OrcaBool>,
            pub(crate) adaptive_infill_mode: Option<ProcessAdaptiveInfillMode>,
            pub(crate) adaptive_infill_interior_density: Option<Percent>,
            pub(crate) adaptive_infill_gradient: Option<ProcessAdaptiveInfillGradient>,
            pub(crate) filament_ironing_flow: Option<OrcaPercentsNullable>,
            pub(crate) filament_ironing_spacing: Option<OrcaFloatsNullable>,
            pub(crate) filament_ironing_inset: Option<OrcaFloatsNullable>,
            pub(crate) filament_ironing_speed: Option<OrcaFloatsNullable>,
            pub(crate) small_support_perimeter_speed: Option<OrcaFloatOrPercentsNullable>,
            pub(crate) small_support_perimeter_threshold: Option<OrcaFloatsNullable>,
            pub(crate) extruder: Option<OrcaInt>,
        }

        impl RegionOptionOverrides {
            pub(crate) fn accepts_key(key: &str) -> bool {
                matches!(key, $($key)|*)
                    || matches!(
                        key,
                        "top_surface_fill_order"
                            | "bottom_surface_fill_order"
                            | "center_of_surface_pattern"
                            | "separated_infills"
                            | "adaptive_infill_mode"
                            | "adaptive_infill_interior_density"
                            | "adaptive_infill_gradient"
                            | "filament_ironing_flow"
                            | "filament_ironing_spacing"
                            | "filament_ironing_inset"
                            | "filament_ironing_speed"
                            | "small_support_perimeter_speed"
                            | "small_support_perimeter_threshold"
                            | "extruder"
                    )
            }

            pub(crate) fn deserialize_known_field(
                &mut self,
                key: &str,
                value: &str,
            ) -> Result<bool, SliceError> {
                match key {
                    $($key => {
                        self.$field = Some(deserialize_value(key, value)?);
                        Ok(true)
                    }),*,
                    "top_surface_fill_order" => {
                        self.top_surface_fill_order = Some(deserialize_value(key, value)?);
                        Ok(true)
                    }
                    "bottom_surface_fill_order" => {
                        self.bottom_surface_fill_order = Some(deserialize_value(key, value)?);
                        Ok(true)
                    }
                    "center_of_surface_pattern" => {
                        self.center_of_surface_pattern = Some(deserialize_value(key, value)?);
                        Ok(true)
                    }
                    "separated_infills" => {
                        self.separated_infills = Some(deserialize_value(key, value)?);
                        Ok(true)
                    }
                    "adaptive_infill_mode" => {
                        self.adaptive_infill_mode = Some(deserialize_value(key, value)?);
                        Ok(true)
                    }
                    "adaptive_infill_interior_density" => {
                        self.adaptive_infill_interior_density = Some(deserialize_value(key, value)?);
                        Ok(true)
                    }
                    "adaptive_infill_gradient" => {
                        self.adaptive_infill_gradient = Some(deserialize_value(key, value)?);
                        Ok(true)
                    }
                    "filament_ironing_flow" => {
                        self.filament_ironing_flow = Some(deserialize_value(key, value)?);
                        Ok(true)
                    }
                    "filament_ironing_spacing" => {
                        self.filament_ironing_spacing = Some(deserialize_value(key, value)?);
                        Ok(true)
                    }
                    "filament_ironing_inset" => {
                        self.filament_ironing_inset = Some(deserialize_value(key, value)?);
                        Ok(true)
                    }
                    "filament_ironing_speed" => {
                        self.filament_ironing_speed = Some(deserialize_value(key, value)?);
                        Ok(true)
                    }
                    "small_support_perimeter_speed" => {
                        self.small_support_perimeter_speed = Some(deserialize_value(key, value)?);
                        Ok(true)
                    }
                    "small_support_perimeter_threshold" => {
                        self.small_support_perimeter_threshold =
                            Some(deserialize_value(key, value)?);
                        Ok(true)
                    }
                    "extruder" => {
                        self.extruder = Some(deserialize_value(key, value)?);
                        Ok(true)
                    }
                    _ => Ok(false),
                }
            }

            pub(crate) fn serialized_options(
                &self,
            ) -> Result<BTreeMap<String, String>, SliceError> {
                let mut options = BTreeMap::new();
                $(
                    if let Some(value) = &self.$field {
                        options.insert($key.to_owned(), serialize_option(value)?);
                    }
                )*
                if let Some(value) = &self.top_surface_fill_order {
                    options.insert(
                        "top_surface_fill_order".to_owned(),
                        serialize_option(value)?,
                    );
                }
                if let Some(value) = &self.bottom_surface_fill_order {
                    options.insert(
                        "bottom_surface_fill_order".to_owned(),
                        serialize_option(value)?,
                    );
                }
                if let Some(value) = &self.center_of_surface_pattern {
                    options.insert(
                        "center_of_surface_pattern".to_owned(),
                        serialize_option(value)?,
                    );
                }
                if let Some(value) = &self.separated_infills {
                    options.insert(
                        "separated_infills".to_owned(),
                        serialize_option(value)?,
                    );
                }
                if let Some(value) = &self.adaptive_infill_mode {
                    options.insert(
                        "adaptive_infill_mode".to_owned(),
                        serialize_option(value)?,
                    );
                }
                if let Some(value) = &self.adaptive_infill_interior_density {
                    options.insert(
                        "adaptive_infill_interior_density".to_owned(),
                        serialize_option(value)?,
                    );
                }
                if let Some(value) = &self.adaptive_infill_gradient {
                    options.insert(
                        "adaptive_infill_gradient".to_owned(),
                        serialize_option(value)?,
                    );
                }
                if let Some(value) = &self.filament_ironing_flow {
                    options.insert("filament_ironing_flow".to_owned(), serialize_option(value)?);
                }
                if let Some(value) = &self.filament_ironing_spacing {
                    options.insert(
                        "filament_ironing_spacing".to_owned(),
                        serialize_option(value)?,
                    );
                }
                if let Some(value) = &self.filament_ironing_inset {
                    options.insert(
                        "filament_ironing_inset".to_owned(),
                        serialize_option(value)?,
                    );
                }
                if let Some(value) = &self.filament_ironing_speed {
                    options.insert("filament_ironing_speed".to_owned(), serialize_option(value)?);
                }
                if let Some(value) = &self.small_support_perimeter_speed {
                    options.insert(
                        "small_support_perimeter_speed".to_owned(),
                        serialize_option(value)?,
                    );
                }
                if let Some(value) = &self.small_support_perimeter_threshold {
                    options.insert(
                        "small_support_perimeter_threshold".to_owned(),
                        serialize_option(value)?,
                    );
                }
                if let Some(value) = &self.extruder {
                    options.insert("extruder".to_owned(), serialize_option(value)?);
                }
                Ok(options)
            }

            /// Erases `key` (`DynamicConfig::erase`); false when no field holds it.
            pub(crate) fn erase_known_field(&mut self, key: &str) -> bool {
                match key {
                    $($key => self.$field = None),*,
                    "top_surface_fill_order" => self.top_surface_fill_order = None,
                    "bottom_surface_fill_order" => self.bottom_surface_fill_order = None,
                    "center_of_surface_pattern" => self.center_of_surface_pattern = None,
                    "separated_infills" => self.separated_infills = None,
                    "adaptive_infill_mode" => self.adaptive_infill_mode = None,
                    "adaptive_infill_interior_density" => {
                        self.adaptive_infill_interior_density = None
                    }
                    "adaptive_infill_gradient" => self.adaptive_infill_gradient = None,
                    "filament_ironing_flow" => self.filament_ironing_flow = None,
                    "filament_ironing_spacing" => self.filament_ironing_spacing = None,
                    "filament_ironing_inset" => self.filament_ironing_inset = None,
                    "filament_ironing_speed" => self.filament_ironing_speed = None,
                    "small_support_perimeter_speed" => self.small_support_perimeter_speed = None,
                    "small_support_perimeter_threshold" => {
                        self.small_support_perimeter_threshold = None
                    }
                    "extruder" => self.extruder = None,
                    _ => return false,
                }
                true
            }


        }
    };
}

region_option_fields!(declare_region_option_overrides);

macro_rules! declare_region_option_overrides_serialize {
    ($($field:ident => $key:literal: $ty:ty = $default:expr),* $(,)?) => {
        impl serde::Serialize for RegionOptionOverrides {
            fn serialize<S>(
                &self,
                serializer: S,
            ) -> Result<S::Ok, S::Error>
            where
                S: serde::Serializer,
            {
                use serde::ser::SerializeMap;
                let mut map = serializer.serialize_map(None)?;
                $(if let Some(value) = &self.$field {
                    map.serialize_entry($key, value)?;
                })*
                if let Some(value) = &self.top_surface_fill_order {
                    map.serialize_entry("top_surface_fill_order", value)?;
                }
                if let Some(value) = &self.bottom_surface_fill_order {
                    map.serialize_entry("bottom_surface_fill_order", value)?;
                }
                if let Some(value) = &self.center_of_surface_pattern {
                    map.serialize_entry("center_of_surface_pattern", value)?;
                }
                if let Some(value) = &self.separated_infills {
                    map.serialize_entry("separated_infills", value)?;
                }
                if let Some(value) = &self.adaptive_infill_mode {
                    map.serialize_entry("adaptive_infill_mode", value)?;
                }
                if let Some(value) = &self.adaptive_infill_interior_density {
                    map.serialize_entry("adaptive_infill_interior_density", value)?;
                }
                if let Some(value) = &self.adaptive_infill_gradient {
                    map.serialize_entry("adaptive_infill_gradient", value)?;
                }
                if let Some(value) = &self.filament_ironing_flow {
                    map.serialize_entry("filament_ironing_flow", value)?;
                }
                if let Some(value) = &self.filament_ironing_spacing {
                    map.serialize_entry("filament_ironing_spacing", value)?;
                }
                if let Some(value) = &self.filament_ironing_inset {
                    map.serialize_entry("filament_ironing_inset", value)?;
                }
                if let Some(value) = &self.filament_ironing_speed {
                    map.serialize_entry("filament_ironing_speed", value)?;
                }
                if let Some(value) = &self.small_support_perimeter_speed {
                    map.serialize_entry("small_support_perimeter_speed", value)?;
                }
                if let Some(value) = &self.small_support_perimeter_threshold {
                    map.serialize_entry("small_support_perimeter_threshold", value)?;
                }
                if let Some(value) = &self.extruder {
                    map.serialize_entry("extruder", value)?;
                }
                map.end()
            }
        }
    };
}

region_option_fields!(declare_region_option_overrides_serialize);
