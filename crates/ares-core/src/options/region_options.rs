use crate::options::OrcaFloatOrPercentsNullable;

use super::{
    FilamentRegionSourceOptions, FloatOrPercent, Nullable, OrcaBool, OrcaBoolsNullable, OrcaFloat,
    OrcaFloatsNullable, OrcaInt, OrcaInts, OrcaString, OrcaStrings, Percent,
    ProcessAdaptiveInfillGradient, ProcessAdaptiveInfillMode, ProcessCounterboreHoleBridging,
    ProcessEnsureVerticalShellThickness, ProcessFuzzySkinMode, ProcessFuzzySkinType,
    ProcessInfillPattern, ProcessIroningType, ProcessNoiseType, ProcessRegionSourceOptions,
    ProcessSeamScarfType, ProcessSurfaceFillOrder, ProcessTopSurfaceExpansionDirection,
    ProcessWallDirection, ProcessWallSequence, region_fields::region_option_fields,
};

mod merge;
mod metadata;
pub(crate) use metadata::unescape_strings_cstyle;
mod normalization;
mod overrides;

pub use overrides::RegionOptionOverrides;

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) enum RegionBase<'a> {
    ModelPart {
        process: &'a ProcessRegionSourceOptions,
        object: Option<&'a RegionOptionOverrides>,
        layer_range: Option<&'a RegionOptionOverrides>,
    },
    Modifier {
        parent: &'a RegionOptions,
    },
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct RegionOverrideSources<'a> {
    pub(crate) base: RegionBase<'a>,
    pub(crate) volume: &'a RegionOptionOverrides,
    pub(crate) material: Option<&'a RegionOptionOverrides>,
}

macro_rules! declare_region_options {
    ($($field:ident => $key:literal: $ty:ty = $default:expr),* $(,)?) => {
        #[derive(Clone, Debug, PartialEq)]
        pub struct RegionOptions {
            $(pub $field: $ty),*,
            pub top_surface_fill_order: ProcessSurfaceFillOrder,
            pub bottom_surface_fill_order: ProcessSurfaceFillOrder,
            pub center_of_surface_pattern: crate::ProcessCenterOfSurfacePattern,
            pub separated_infills: OrcaBool,
            pub adaptive_infill_mode: ProcessAdaptiveInfillMode,
            pub adaptive_infill_interior_density: Percent,
            pub adaptive_infill_gradient: ProcessAdaptiveInfillGradient,
            pub filament_ironing_flow: Percent,
            pub filament_ironing_spacing: OrcaFloat,
            pub filament_ironing_inset: OrcaFloat,
            pub filament_ironing_speed: OrcaFloat,
            pub filament_ironing_flow_source: Vec<Nullable<Percent>>,
            pub filament_ironing_spacing_source: Vec<Nullable<OrcaFloat>>,
            pub filament_ironing_inset_source: Vec<Nullable<OrcaFloat>>,
            pub filament_ironing_speed_source: Vec<Nullable<OrcaFloat>>,
            pub filament_ironing_flow_override: Vec<Nullable<Percent>>,
            pub filament_ironing_spacing_override: Vec<Nullable<OrcaFloat>>,
            pub filament_ironing_inset_override: Vec<Nullable<OrcaFloat>>,
            pub filament_ironing_speed_override: Vec<Nullable<OrcaFloat>>,
            pub small_support_perimeter_speed: OrcaFloatOrPercentsNullable,
            pub small_support_perimeter_threshold: OrcaFloatsNullable,
        }

        impl RegionOptions {
            #[cfg_attr(not(test), allow(dead_code))]
            pub(crate) fn from_base(base: &ProcessRegionSourceOptions) -> Self {
                Self {
                    $($field: base.$field.clone()),*,
                    top_surface_fill_order: base.top_surface_fill_order,
                    bottom_surface_fill_order: base.bottom_surface_fill_order,
                    center_of_surface_pattern: base.center_of_surface_pattern,
                    separated_infills: base.separated_infills,
                    adaptive_infill_mode: base.adaptive_infill_mode,
                    adaptive_infill_interior_density: base.adaptive_infill_interior_density,
                    adaptive_infill_gradient: base.adaptive_infill_gradient,
                    filament_ironing_flow: base.ironing_flow,
                    filament_ironing_spacing: base.ironing_spacing,
                    filament_ironing_inset: base.ironing_inset,
                    filament_ironing_speed: base.ironing_speed,
                    filament_ironing_flow_source: vec![Nullable::Nil],
                    filament_ironing_spacing_source: vec![Nullable::Nil],
                    filament_ironing_inset_source: vec![Nullable::Nil],
                    filament_ironing_speed_source: vec![Nullable::Nil],
                    filament_ironing_flow_override: Vec::new(),
                    filament_ironing_spacing_override: Vec::new(),
                    filament_ironing_inset_override: Vec::new(),
                    filament_ironing_speed_override: Vec::new(),
                    small_support_perimeter_speed: base.small_support_perimeter_speed.clone(),
                    small_support_perimeter_threshold: base.small_support_perimeter_threshold.clone(),
                }
            }

            fn from_parent(parent: &Self) -> Self {
                Self {
                    $($field: parent.$field.clone()),*,
                    top_surface_fill_order: parent.top_surface_fill_order,
                    bottom_surface_fill_order: parent.bottom_surface_fill_order,
                    center_of_surface_pattern: parent.center_of_surface_pattern,
                    separated_infills: parent.separated_infills,
                    adaptive_infill_mode: parent.adaptive_infill_mode,
                    adaptive_infill_interior_density: parent.adaptive_infill_interior_density,
                    adaptive_infill_gradient: parent.adaptive_infill_gradient,
                    filament_ironing_flow: parent.ironing_flow,
                    filament_ironing_spacing: parent.ironing_spacing,
                    filament_ironing_inset: parent.ironing_inset,
                    filament_ironing_speed: parent.ironing_speed,
                    filament_ironing_flow_source: parent.filament_ironing_flow_source.clone(),
                    filament_ironing_spacing_source: parent
                        .filament_ironing_spacing_source
                        .clone(),
                    filament_ironing_inset_source: parent.filament_ironing_inset_source.clone(),
                    filament_ironing_speed_source: parent.filament_ironing_speed_source.clone(),
                    filament_ironing_flow_override: parent.filament_ironing_flow_override.clone(),
                    filament_ironing_spacing_override: parent
                        .filament_ironing_spacing_override
                        .clone(),
                    filament_ironing_inset_override: parent
                        .filament_ironing_inset_override
                        .clone(),
                    filament_ironing_speed_override: parent
                        .filament_ironing_speed_override
                        .clone(),
                    small_support_perimeter_speed: parent.small_support_perimeter_speed.clone(),
                    small_support_perimeter_threshold: parent
                        .small_support_perimeter_threshold
                        .clone(),
                }
            }




        }
    };
}

region_option_fields!(declare_region_options);

impl RegionOptions {
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn resolve(
        filament: &FilamentRegionSourceOptions,
        sources: RegionOverrideSources<'_>,
        num_extruders: usize,
        process_variant_indices: &[usize],
    ) -> Self {
        merge::resolve(filament, sources, num_extruders, process_variant_indices)
    }
}
