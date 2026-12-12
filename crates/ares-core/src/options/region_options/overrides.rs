#![cfg_attr(not(test), allow(dead_code))]

use crate::options::OrcaFloatOrPercentsNullable;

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
use crate::options::config_export::value::serialize_config_value;

fn deserialize_value<T>(key: &str, value: &str) -> Result<T, SliceError>
where
    T: RegionMetadataCodec,
{
    T::deserialize_metadata(value).map_err(|error| {
        SliceError::InvalidInput(format!("invalid Orca region option {key}: {error}"))
    })
}

fn serialize_option<T>(value: &T) -> Result<String, SliceError>
where
    T: serde::Serialize,
{
    serialize_config_value(value)
        .map(|serialized| serialized.token)
        .map_err(|error| SliceError::InvalidInput(error.to_string()))
}

macro_rules! declare_region_option_overrides {
    ($($field:ident => $key:literal: $ty:ty = $default:expr),* $(,)?) => {
        #[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
        pub struct RegionOptionOverrides {
            $(#[serde(rename = $key, skip_serializing_if = "Option::is_none")]
            pub(crate) $field: Option<$ty>),*,
            #[serde(rename = "top_surface_fill_order", skip_serializing_if = "Option::is_none")]
            pub(crate) top_surface_fill_order: Option<ProcessSurfaceFillOrder>,
            #[serde(rename = "bottom_surface_fill_order", skip_serializing_if = "Option::is_none")]
            pub(crate) bottom_surface_fill_order: Option<ProcessSurfaceFillOrder>,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub(crate) center_of_surface_pattern: Option<crate::ProcessCenterOfSurfacePattern>,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub(crate) separated_infills: Option<OrcaBool>,
            #[serde(rename = "adaptive_infill_mode", skip_serializing_if = "Option::is_none")]
            pub(crate) adaptive_infill_mode: Option<ProcessAdaptiveInfillMode>,
            #[serde(rename = "adaptive_infill_interior_density", skip_serializing_if = "Option::is_none")]
            pub(crate) adaptive_infill_interior_density: Option<Percent>,
            #[serde(rename = "adaptive_infill_gradient", skip_serializing_if = "Option::is_none")]
            pub(crate) adaptive_infill_gradient: Option<ProcessAdaptiveInfillGradient>,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub(crate) extruder: Option<OrcaInt>,
        }

        impl RegionOptionOverrides {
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
                if let Some(value) = &self.extruder {
                    options.insert("extruder".to_owned(), serialize_option(value)?);
                }
                Ok(options)
            }


        }
    };
}

region_option_fields!(declare_region_option_overrides);
