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
    pub(in crate::profiles) inherited_user: bool,
    pub(in crate::profiles) complete_levels: bool,
    pub(in crate::profiles) extend_keys: Option<&'a [String]>,
}

pub(in crate::profiles) fn apply_vendor_level<A>(
    context: LevelContext<'_>,
    raw: &mut ProjectSettingsRaw,
    authored: &mut ProjectSettingsRaw,
    after: &mut A,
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
    if context.complete_levels && context.inherited_user {
        super::super::preset_merge::merge_inherited_preset(raw, authored, context.kind)?;
        if context.kind == ProfileKind::Machine {
            super::super::preset_normalization::complete_machine_variants(raw, true)?;
        }
        super::super::preset_normalization::normalize(raw, context.kind)?;
        return Ok(());
    }
    after(authored, raw)?;
    if context.complete_levels {
        super::super::preset_normalization::replace_nil_from_defaults(authored, raw)?;
    }
    raw.extend(std::mem::take(authored).into_entries());
    if context.complete_levels {
        let done = match context.extend_keys {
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
        let mut authored = ProjectSettingsRaw::default();
        authored.extend(layer.fields.clone());
        (hooks.before)(layer, &mut authored)?;
        let mut after = |authored: &mut ProjectSettingsRaw, raw: &ProjectSettingsRaw| {
            (hooks.after)(layer, authored, raw)
        };
        apply_vendor_level(
            LevelContext {
                legacy_normalized: layer.legacy_normalized,
                instantiation: layer.instantiation.as_deref(),
                kind,
                inherited_user: *scope == Scope::User
                    && layer
                        .inherits
                        .as_deref()
                        .is_some_and(|parent| !parent.is_empty()),
                complete_levels: hooks.complete_levels,
                extend_keys: None,
            },
            raw,
            &mut authored,
            &mut after,
        )?;
    }
    if hooks.complete_levels {
        super::super::preset_normalization::normalize(raw, kind)?;
    }
    Ok(())
}
