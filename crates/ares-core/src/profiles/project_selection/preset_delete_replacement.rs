//! `Tab::select_preset("", true)` (`Tab.cpp:7537-7558`): the preset selected after deleting one.

use super::preset_name::PresetNameContext;
use crate::{
    ProfileKind, SliceError,
    profiles::catalog::{Catalog, PresetCatalogHandle, filament_installed, sort_key},
};

impl PresetCatalogHandle {
    /// `select_preset("", true)`: the parent when visible, else the first visible
    /// preset; a root takes the next visible preset in sorted order, else the
    /// previous one. Invisible presets, missing parents and the deleted preset
    /// itself are skipped.
    pub fn delete_replacement(
        &self,
        kind: &str,
        name: &str,
        installed_filaments: &[String],
    ) -> Result<Option<String>, SliceError> {
        let kind = match kind {
            "process" => ProfileKind::Process,
            "filament" => ProfileKind::Filament,
            "machine" => ProfileKind::Machine,
            other => {
                return Err(SliceError::InvalidInput(format!(
                    "invalid preset kind: {other}"
                )));
            }
        };
        let catalog = self.catalog();
        let context = PresetNameContext {
            printer: None,
            process: None,
            installed: installed_filaments.to_vec(),
        };
        let mut names: Vec<String> = catalog
            .selectable_positions(kind)
            .into_iter()
            .filter(|position| catalog.missing_parent(*position).is_none())
            .filter(|position| visible(catalog, kind, *position, &context))
            .map(|position| catalog.document(position).name.clone())
            .collect();
        names.sort_by(|left, right| match kind {
            ProfileKind::Filament => sort_key(left).cmp(&sort_key(right)),
            _ => left.as_bytes().cmp(right.as_bytes()),
        });
        if let Some(position) = catalog.selectable_position(kind, name)
            && let Some(parent) = catalog.leaf_inherits(position)
        {
            if catalog
                .selectable_position(kind, &parent)
                .is_some_and(|parent_position| {
                    catalog.missing_parent(parent_position).is_none()
                        && visible(catalog, kind, parent_position, &context)
                })
            {
                return Ok(Some(parent));
            }
            return Ok(names.into_iter().find(|candidate| candidate != name));
        }
        let Some(index) = names.iter().position(|candidate| candidate == name) else {
            return Ok(None);
        };
        Ok(names
            .get(index + 1)
            .or_else(|| {
                index
                    .checked_sub(1)
                    .and_then(|previous| names.get(previous))
            })
            .cloned())
    }
}

fn visible(
    catalog: &Catalog,
    kind: ProfileKind,
    position: usize,
    context: &PresetNameContext,
) -> bool {
    if catalog.is_user_scope(position) {
        return true;
    }
    match kind {
        ProfileKind::Process => true,
        ProfileKind::Machine => {
            let Ok((model, variant)) = catalog.printer_identity(position) else {
                return false;
            };
            catalog.is_visible_printer(position, (&model, &variant))
        }
        ProfileKind::Filament => filament_installed(catalog.document(position), Some(context)),
    }
}
