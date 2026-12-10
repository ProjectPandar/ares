#![cfg_attr(not(test), allow(dead_code))]

use crate::options::OrcaFloatOrPercentsNullable;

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
                    "extruder" => self.extruder = None,
                    _ => return false,
                }
                true
            }


        }
    };
}

region_option_fields!(declare_region_option_overrides);
