use super::super::super::catalog::Catalog;
use super::super::config::PresetConfig;
use crate::{ProfileKind, SliceError, project::raw_settings::ProjectSettingsRaw};

pub(in crate::profiles::project_selection) fn load_config(
    catalog: &Catalog,
    kind: ProfileKind,
    position: usize,
) -> Result<(PresetConfig, String), SliceError> {
    let system = !catalog.is_user_scope(position);
    let mut filament_id = String::new();
    if !system {
        let mut config = PresetConfig::defaults(kind)?;
        let layers = catalog.resolved_layers_with_scope(position)?;
        for (_, layer) in &layers {
            if let Some(value) = layer.fields.get("filament_id") {
                filament_id = value.token().unwrap_or_default();
            }
        }
        let resolved = crate::profiles::catalog::resolved_fields(catalog, position, kind)?;
        for (key, value) in resolved.entries() {
            if config.0.contains_key(key) {
                config.0.insert(key.clone(), value.clone());
            }
        }
        config.set_string(
            "inherits",
            catalog.leaf_inherits(position).unwrap_or_default(),
        );
        return Ok((config, filament_id));
    }
    let (raw, state_filament_id) = system_chain(catalog, kind, position)?;
    filament_id = state_filament_id;
    let mut config = PresetConfig(raw);
    crate::profiles::preset_normalization::normalize(&mut config.0, kind)?;
    config.set_string("inherits", String::new());
    // Values from the layers were normalized before the merge and the defaults are parsed.
    Ok((config, filament_id))
}

fn system_chain(
    catalog: &Catalog,
    kind: ProfileKind,
    position: usize,
) -> Result<(ProjectSettingsRaw, String), SliceError> {
    use crate::profiles::catalog::ChainState;
    let allowed = crate::profiles::project_refresh::default_preset_fields_ref(kind)?;
    let chain = catalog.chain_positions(position)?;
    let mut cached_at = None;
    for (index, &member) in chain.iter().enumerate() {
        if catalog.cached_chain_state(member).is_some() {
            cached_at = Some(index);
        }
    }
    let base = cached_at.and_then(|index| catalog.cached_chain_state(chain[index]));
    let start = cached_at.map_or(0, |index| index + 1);
    let mut raw = match &base {
        Some(state) => state.raw.clone(),
        None => PresetConfig::defaults(kind)?.0,
    };
    let mut filament_id = base
        .as_ref()
        .map(|s| s.filament_id.clone())
        .unwrap_or_default();
    let mut extended = base.is_some();
    for (chain_index, &member) in chain.iter().enumerate().skip(start) {
        let mut visiting: std::collections::BTreeSet<usize> =
            chain[..=chain_index].iter().copied().collect();
        let document = catalog.resolved_layer_document(member, &mut visiting)?;
        if let Some(value) = document.fields.get("filament_id") {
            filament_id = value.token().unwrap_or_default();
        }
        let machine = kind == ProfileKind::Machine;
        let instantiation = document.instantiation.clone();
        let legacy_normalized = document.legacy_normalized;
        let mut authored = ProjectSettingsRaw::default();
        match document {
            std::borrow::Cow::Owned(document) => authored.extend(document.fields),
            std::borrow::Cow::Borrowed(document) => authored.extend(document.fields.clone()),
        }
        if !legacy_normalized {
            authored.handle_legacy();
        }
        authored
            .normalize_authored_preset_vectors()
            .map_err(SliceError::InvalidInput)?;
        if machine {
            authored.normalize_loaded_composites();
        }
        let drop: Vec<String> = authored
            .entries()
            .filter(|(key, _)| !allowed.contains_key(*key))
            .map(|(key, _)| key.clone())
            .collect();
        for key in drop {
            authored.remove(&key);
        }
        crate::profiles::preset_normalization::replace_nil_from_defaults(&mut authored, &raw)?;
        let extend_keys: Vec<String> = authored
            .entries()
            .filter(|(key, _)| crate::profiles::preset_normalization::is_extend_group_key(key))
            .map(|(key, _)| key.clone())
            .collect();
        let sizes_before = crate::profiles::preset_normalization::extend_sizes(&raw);
        raw.extend(authored.into_entries());
        if extended
            && crate::profiles::preset_normalization::extend_sizes(&raw) == sizes_before
            && crate::profiles::preset_normalization::extend_selected_keys(&mut raw, &extend_keys)?
        {
        } else {
            crate::profiles::preset_normalization::extend_default_config_length(&mut raw)?;
            extended = true;
        }
        if machine && instantiation.as_deref() != Some("false") {
            crate::profiles::preset_normalization::normalize_machine(&mut raw)?;
        }
        if catalog.is_parent_position(member) {
            catalog.store_chain_state(
                member,
                ChainState {
                    raw: raw.clone(),
                    filament_id: filament_id.clone(),
                },
            );
        }
    }
    Ok((raw, filament_id))
}

pub(in crate::profiles::project_selection) fn identity(kind: ProfileKind) -> &'static str {
    match kind {
        ProfileKind::Process => "print_settings_id",
        ProfileKind::Machine => "printer_settings_id",
        ProfileKind::Filament => "filament_settings_id",
    }
}
