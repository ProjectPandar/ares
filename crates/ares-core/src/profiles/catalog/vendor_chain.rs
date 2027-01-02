//! `PresetBundle::resolve_vendor_preset` (`PresetBundle.cpp:8108-8290`):
//! each installed vendor level is extended and normalized before its children
//! inherit it.

use std::borrow::Cow;

use super::{ProfileDocument, Scope};
use crate::{ProfileKind, SliceError, project::raw_settings::ProjectSettingsRaw};

pub(in crate::profiles) struct LevelContext<'a> {
    pub(in crate::profiles) legacy_normalized: bool,
    pub(in crate::profiles) instantiation: Option<&'a str>,
    pub(in crate::profiles) kind: ProfileKind,
}

pub(in crate::profiles) fn apply_vendor_level<A>(
    context: LevelContext<'_>,
    raw: &mut ProjectSettingsRaw,
    authored: &mut ProjectSettingsRaw,
    after: &mut A,
    complete_levels: bool,
    extend_keys: Option<&[String]>,
) -> Result<(), SliceError>
where
    A: FnMut(&mut ProjectSettingsRaw, &ProjectSettingsRaw) -> Result<(), SliceError>,
{
    if !context.legacy_normalized {
        authored.handle_legacy();
    }
    authored
        .normalize_authored_preset_vectors()
        .map_err(SliceError::InvalidInput)?;
    after(authored, raw)?;
    if complete_levels {
        super::super::preset_normalization::replace_nil_from_defaults(authored, raw)?;
    }
    raw.extend(std::mem::take(authored).into_entries());
    if complete_levels {
        let done = match extend_keys {
            Some(keys) => {
                super::super::preset_normalization::extend_config_length(raw, Some(keys))?
            }
            None => false,
        };
        if !done {
            super::super::preset_normalization::extend_config_length(raw, None)?;
        }
        if context.kind == ProfileKind::Machine && context.instantiation != Some("false") {
            super::super::preset_normalization::normalize_machine(raw)?;
        }
    }
    Ok(())
}

pub(in crate::profiles) struct VendorChainHooks<B, A> {
    pub(in crate::profiles) before: B,
    pub(in crate::profiles) after: A,
    pub(in crate::profiles) complete_levels: bool,
}

pub(in crate::profiles) fn resolve_vendor_chain<B, A>(
    layers: &[(Scope, Cow<'_, ProfileDocument>)],
    kind: ProfileKind,
    raw: &mut ProjectSettingsRaw,
    hooks: &mut VendorChainHooks<B, A>,
) -> Result<(), SliceError>
where
    B: FnMut(&ProfileDocument, &mut ProjectSettingsRaw) -> Result<(), SliceError>,
    A: FnMut(
        &ProfileDocument,
        &mut ProjectSettingsRaw,
        &ProjectSettingsRaw,
    ) -> Result<(), SliceError>,
{
    for (scope, layer) in layers {
        let inherited_user = hooks.complete_levels
            && *scope == Scope::User
            && layer
                .inherits
                .as_deref()
                .is_some_and(|parent| !parent.is_empty());
        let mut authored = ProjectSettingsRaw::default();
        authored.extend(layer.fields.clone());
        (hooks.before)(layer, &mut authored)?;
        if inherited_user {
            if !layer.legacy_normalized {
                authored.handle_legacy();
            }
            authored
                .normalize_authored_preset_vectors()
                .map_err(SliceError::InvalidInput)?;
            super::super::preset_merge::merge_inherited_preset(raw, &authored, kind)?;
            if kind == ProfileKind::Machine {
                // Preset.cpp:355-371 pads inherited printer variant vectors and never truncates.
                super::super::preset_normalization::complete_machine_variants(raw, true)?;
            }
            super::super::preset_normalization::normalize(raw, kind)?;
            continue;
        }
        {
            let mut after = |authored: &mut ProjectSettingsRaw, raw: &ProjectSettingsRaw| {
                (hooks.after)(layer, authored, raw)
            };
            apply_vendor_level(
                LevelContext {
                    legacy_normalized: layer.legacy_normalized,
                    instantiation: layer.instantiation.as_deref(),
                    kind,
                },
                raw,
                &mut authored,
                &mut after,
                hooks.complete_levels,
                None,
            )?;
        }
    }
    if hooks.complete_levels {
        super::super::preset_normalization::normalize(raw, kind)?;
    }
    Ok(())
}
