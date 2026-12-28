use crate::options::project_variants::{apply_nullable_vector, apply_plain_vector};

use super::{
    super::{FilamentRegionSourceOptions, Nullable, OrcaInt, region_fields::region_option_fields},
    RegionBase, RegionOptionOverrides, RegionOptions, RegionOverrideSources, normalization,
};

struct FeatureFilamentOverrideMask {
    sparse_infill_filament_id: bool,
    internal_solid_filament_id: bool,
    top_surface_filament_id: bool,
    bottom_surface_filament_id: bool,
    outer_wall_filament_id: bool,
    inner_wall_filament_id: bool,
}

pub(super) fn resolve(
    filament: &FilamentRegionSourceOptions,
    sources: RegionOverrideSources<'_>,
    num_extruders: usize,
    process_variant_indices: &[usize],
) -> RegionOptions {
    let (mut options, mut mask, layer_range) = match sources.base {
        RegionBase::ModelPart {
            process,
            object,
            layer_range,
        } => {
            let mut options = RegionOptions::from_base(process);
            let mut mask = FeatureFilamentOverrideMask::from_model_part(&options);
            if let Some(object) = object {
                apply_overrides(&mut options, object, &mut mask, process_variant_indices);
            }
            (options, mask, layer_range)
        }
        RegionBase::Modifier { parent } => (
            RegionOptions::from_parent(parent),
            FeatureFilamentOverrideMask::clear(),
            None,
        ),
    };

    apply_overrides(
        &mut options,
        sources.volume,
        &mut mask,
        process_variant_indices,
    );
    if let Some(material) = sources.material {
        apply_overrides(&mut options, material, &mut mask, process_variant_indices);
    }
    if let Some(layer_range) = layer_range {
        apply_overrides(
            &mut options,
            layer_range,
            &mut mask,
            process_variant_indices,
        );
    }
    normalization::normalize(&mut options, num_extruders);
    select_ironing(&mut options, filament);
    options
}

fn merge_nullable_override<T: Copy>(
    source: &[Nullable<T>],
    override_values: &[Nullable<T>],
    index: usize,
    fallback: T,
) -> (Vec<Nullable<T>>, T) {
    let effective_len = source.len().max(override_values.len());
    let mut effective = Vec::with_capacity(effective_len);
    for slot in 0..effective_len {
        let override_value = override_values
            .get(slot)
            .or_else(|| override_values.first());
        let filament_value = source.get(slot).or_else(|| source.first());
        effective.push(match (override_value, filament_value) {
            (Some(Nullable::Value(value)), _) => Nullable::Value(*value),
            (_, Some(Nullable::Value(value))) => Nullable::Value(*value),
            _ => Nullable::Nil,
        });
    }
    // `ConfigOptionVector::get_at` clamps out-of-range indices to the front
    // (`Config.hpp:676-680,902`).
    let resolved = effective
        .get(index)
        .or_else(|| effective.first())
        .and_then(|value| match value {
            Nullable::Value(value) => Some(*value),
            Nullable::Nil => None,
        })
        .unwrap_or(fallback);
    (effective, resolved)
}

fn select_ironing(options: &mut RegionOptions, filament: &FilamentRegionSourceOptions) {
    let index = options.top_surface_filament_id.0 as usize - 1;
    (
        options.filament_ironing_flow_source,
        options.filament_ironing_flow,
    ) = merge_nullable_override(
        &filament.filament_ironing_flow,
        &options.filament_ironing_flow_override,
        index,
        options.ironing_flow,
    );
    (
        options.filament_ironing_spacing_source,
        options.filament_ironing_spacing,
    ) = merge_nullable_override(
        &filament.filament_ironing_spacing,
        &options.filament_ironing_spacing_override,
        index,
        options.ironing_spacing,
    );
    (
        options.filament_ironing_inset_source,
        options.filament_ironing_inset,
    ) = merge_nullable_override(
        &filament.filament_ironing_inset,
        &options.filament_ironing_inset_override,
        index,
        options.ironing_inset,
    );
    (
        options.filament_ironing_speed_source,
        options.filament_ironing_speed,
    ) = merge_nullable_override(
        &filament.filament_ironing_speed,
        &options.filament_ironing_speed_override,
        index,
        options.ironing_speed,
    );
}

impl FeatureFilamentOverrideMask {
    fn from_model_part(options: &RegionOptions) -> Self {
        Self {
            sparse_infill_filament_id: options.sparse_infill_filament_id.0 > 0,
            internal_solid_filament_id: options.internal_solid_filament_id.0 > 0,
            top_surface_filament_id: options.top_surface_filament_id.0 > 0,
            bottom_surface_filament_id: options.bottom_surface_filament_id.0 > 0,
            outer_wall_filament_id: options.outer_wall_filament_id.0 > 0,
            inner_wall_filament_id: options.inner_wall_filament_id.0 > 0,
        }
    }

    fn clear() -> Self {
        Self {
            sparse_infill_filament_id: false,
            internal_solid_filament_id: false,
            top_surface_filament_id: false,
            bottom_surface_filament_id: false,
            outer_wall_filament_id: false,
            inner_wall_filament_id: false,
        }
    }
}

fn apply_overrides(
    options: &mut RegionOptions,
    source: &RegionOptionOverrides,
    mask: &mut FeatureFilamentOverrideMask,
    process_variant_indices: &[usize],
) {
    macro_rules! apply_fields {
        ($($field:ident => $key:literal: $ty:ident = $default:expr),* $(,)?) => {
            $(apply_field!(options, source, mask, process_variant_indices, $field, $key, $ty);)*
        };
    }
    region_option_fields!(apply_fields);
    if let Some(order) = source.top_surface_fill_order {
        options.top_surface_fill_order = order;
    }
    if let Some(order) = source.bottom_surface_fill_order {
        options.bottom_surface_fill_order = order;
    }
    if let Some(centering) = source.center_of_surface_pattern {
        options.center_of_surface_pattern = centering;
    }
    if let Some(separate) = source.separated_infills {
        options.separated_infills = separate;
    }
    if let Some(mode) = source.adaptive_infill_mode {
        options.adaptive_infill_mode = mode;
    }
    if let Some(density) = source.adaptive_infill_interior_density {
        options.adaptive_infill_interior_density = density;
    }
    if let Some(gradient) = source.adaptive_infill_gradient {
        options.adaptive_infill_gradient = gradient;
    }
    if let Some(value) = &source.filament_ironing_flow {
        apply_nullable_vector(
            &mut options.filament_ironing_flow_override,
            &value.0,
            process_variant_indices,
        );
    }
    if let Some(value) = &source.filament_ironing_spacing {
        apply_nullable_vector(
            &mut options.filament_ironing_spacing_override,
            &value.0,
            process_variant_indices,
        );
    }
    if let Some(value) = &source.filament_ironing_inset {
        apply_nullable_vector(
            &mut options.filament_ironing_inset_override,
            &value.0,
            process_variant_indices,
        );
    }
    if let Some(value) = &source.filament_ironing_speed {
        apply_nullable_vector(
            &mut options.filament_ironing_speed_override,
            &value.0,
            process_variant_indices,
        );
    }
    if let Some(value) = &source.small_support_perimeter_speed {
        apply_nullable_vector(
            &mut options.small_support_perimeter_speed.0,
            &value.0,
            process_variant_indices,
        );
    }
    if let Some(value) = &source.small_support_perimeter_threshold {
        apply_nullable_vector(
            &mut options.small_support_perimeter_threshold.0,
            &value.0,
            process_variant_indices,
        );
    }

    if let Some(extruder) = source.extruder.filter(|value| value.0 > 0) {
        apply_fallbacks!(options, mask, extruder;
            sparse_infill_filament_id,
            internal_solid_filament_id,
            top_surface_filament_id,
            bottom_surface_filament_id,
            outer_wall_filament_id,
            inner_wall_filament_id,
        );
    }
}

macro_rules! apply_field {
    ($options:ident, $source:ident, $mask:ident, $indices:ident, sparse_infill_filament_id, $_key:tt, $ty:ident) => {
        apply_feature(
            &mut $options.sparse_infill_filament_id,
            $source.sparse_infill_filament_id,
            &mut $mask.sparse_infill_filament_id,
        );
    };
    ($options:ident, $source:ident, $mask:ident, $indices:ident, internal_solid_filament_id, $_key:tt, $ty:ident) => {
        apply_feature(
            &mut $options.internal_solid_filament_id,
            $source.internal_solid_filament_id,
            &mut $mask.internal_solid_filament_id,
        );
    };
    ($options:ident, $source:ident, $mask:ident, $indices:ident, top_surface_filament_id, $_key:tt, $ty:ident) => {
        apply_feature(
            &mut $options.top_surface_filament_id,
            $source.top_surface_filament_id,
            &mut $mask.top_surface_filament_id,
        );
    };
    ($options:ident, $source:ident, $mask:ident, $indices:ident, bottom_surface_filament_id, $_key:tt, $ty:ident) => {
        apply_feature(
            &mut $options.bottom_surface_filament_id,
            $source.bottom_surface_filament_id,
            &mut $mask.bottom_surface_filament_id,
        );
    };
    ($options:ident, $source:ident, $mask:ident, $indices:ident, outer_wall_filament_id, $_key:tt, $ty:ident) => {
        apply_feature(
            &mut $options.outer_wall_filament_id,
            $source.outer_wall_filament_id,
            &mut $mask.outer_wall_filament_id,
        );
    };
    ($options:ident, $source:ident, $mask:ident, $indices:ident, inner_wall_filament_id, $_key:tt, $ty:ident) => {
        apply_feature(
            &mut $options.inner_wall_filament_id,
            $source.inner_wall_filament_id,
            &mut $mask.inner_wall_filament_id,
        );
    };
    ($options:ident, $source:ident, $mask:ident, $indices:ident, $field:ident, $_key:tt, OrcaFloatsNullable) => {
        if let Some(value) = &$source.$field
            && !$options.$field.source_equals(value)
        {
            apply_nullable_vector(&mut $options.$field.0, &value.0, $indices);
        }
    };
    ($options:ident, $source:ident, $mask:ident, $indices:ident, $field:ident, $_key:tt, OrcaFloatOrPercentsNullable) => {
        if let Some(value) = &$source.$field
            && !$options.$field.source_equals(value)
        {
            apply_nullable_vector(&mut $options.$field.0, &value.0, $indices);
        }
    };
    ($options:ident, $source:ident, $mask:ident, $indices:ident, $field:ident, $_key:tt, OrcaBoolsNullable) => {
        if let Some(value) = &$source.$field
            && $options.$field != *value
        {
            apply_nullable_vector(&mut $options.$field.0, &value.0, $indices);
        }
    };
    ($options:ident, $source:ident, $mask:ident, $indices:ident, $field:ident, $key:tt, OrcaInts) => {
        apply_plain_field!($options, $source, $indices, $field, $key);
    };
    ($options:ident, $source:ident, $mask:ident, $indices:ident, $field:ident, $key:tt, OrcaStrings) => {
        apply_plain_field!($options, $source, $indices, $field, $key);
    };
    ($options:ident, $source:ident, $mask:ident, $indices:ident, $field:ident, $_key:tt, $ty:ident) => {
        if let Some(value) = &$source.$field {
            $options.$field = value.clone();
        }
    };
}

macro_rules! apply_plain_field {
    ($options:ident, $source:ident, $indices:ident, $field:ident, $key:tt) => {
        if super::super::registry::print_options_with_variant().contains(&$key) {
            if let Some(value) = &$source.$field
                && $options.$field != *value
            {
                apply_plain_vector(&mut $options.$field.0, &value.0, $indices);
            }
        } else if let Some(value) = &$source.$field {
            $options.$field = value.clone();
        }
    };
}

macro_rules! apply_fallbacks {
    ($options:ident, $mask:ident, $extruder:ident; $($field:ident),+ $(,)?) => {
        $(if !$mask.$field { $options.$field = $extruder; })+
    };
}

fn apply_feature(output: &mut OrcaInt, override_value: Option<OrcaInt>, is_explicit: &mut bool) {
    if let Some(value) = override_value {
        if value.0 > 0 {
            *output = value;
            *is_explicit = true;
        } else {
            *is_explicit = false;
        }
    }
}

use {apply_fallbacks, apply_field, apply_plain_field};
