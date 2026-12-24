//! Clipboard copy, cut, paste and group clone (`Selection.cpp:2107-2186`, `:3293-3362`;
//! `docs/architecture/web-plate-copy-paste.md`).

use std::collections::BTreeMap;

use super::{ArrangeScope, PlaterSession, clipboard_placement};
use crate::{ArrangeSettings, ProjectObject, SliceError};

pub(super) fn refused(what: String) -> SliceError {
    SliceError::InvalidInput(what)
}

/// `Selection::EMode` stored by `m_clipboard.set_mode(m_mode)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ClipboardMode {
    #[default]
    Instance,
    Volume,
}

/// The selection clipboard (`Selection::m_clipboard`, `GUI/Selection.hpp:113-140`): owned
/// object snapshots taken by a copy, with the selection mode that decides paste.
#[derive(Clone, Debug, Default)]
pub struct Clipboard {
    pub(super) mode: ClipboardMode,
    pub(super) objects: Vec<ProjectObject>,
}

impl PlaterSession {
    fn selected_instance_groups(
        &self,
        selection: &[(usize, usize)],
    ) -> Result<BTreeMap<usize, Vec<usize>>, SliceError> {
        if selection.is_empty() {
            return Err(refused("no objects selected".to_owned()));
        }
        let mut selected = selection.to_vec();
        selected.sort_unstable();
        selected.dedup();
        let mut grouped = BTreeMap::<usize, Vec<usize>>::new();
        for (object, instance) in selected {
            let item = self
                .project
                .objects()
                .get(object)
                .ok_or_else(|| refused(format!("there is no object {object}")))?;
            if instance >= item.instances().len() {
                return Err(refused(format!(
                    "no instance {instance} of object {object}"
                )));
            }
            grouped.entry(object).or_default().push(instance);
        }
        Ok(grouped)
    }

    /// `Plater::copy_selection_to_clipboard`: a deep copy of the selected instances, grouped in
    /// model order, replaces the clipboard; no model change.
    pub fn copy_objects(
        &self,
        selection: &[(usize, usize)],
        clipboard: &mut Clipboard,
    ) -> Result<(), SliceError> {
        let selected = self.selected_instance_groups(selection)?;
        clipboard.mode = ClipboardMode::Instance;
        clipboard.objects = selected
            .into_iter()
            .map(|(object, instances)| self.project.clipboard_object(object, &instances))
            .collect();
        Ok(())
    }

    /// `Plater::cut_selection_to_clipboard`: copy, then remove the selected instances
    /// (`Selection::erase` -> `delete_from_model_and_list`).
    pub fn cut_objects(
        &mut self,
        selection: &[(usize, usize)],
        clipboard: &mut Clipboard,
    ) -> Result<(), SliceError> {
        self.copy_objects(selection, clipboard)?;
        self.delete_selection(selection)
    }

    /// `Selection::erase` (`Selection.cpp:1893-1996`) for whole instances: remove every selected
    /// instance highest index first; an object whose every instance is selected goes whole.
    pub fn delete_selection(&mut self, selection: &[(usize, usize)]) -> Result<(), SliceError> {
        let selected = self.selected_instance_groups(selection)?;
        for (object, instances) in selected.into_iter().rev() {
            if instances.len() == self.project.objects()[object].instances().len() {
                self.delete_object(object)?;
                continue;
            }
            for instance in instances.into_iter().rev() {
                self.delete_instance(object, instance)?;
            }
        }
        Ok(())
    }

    /// `Plater::paste_from_clipboard`: append one paste of the clipboard, placing it on the
    /// current plate.
    pub fn paste_objects(&mut self, clipboard: &Clipboard) -> Result<(), SliceError> {
        if clipboard.objects.is_empty() {
            return Err(refused("the clipboard is empty".to_owned()));
        }
        if clipboard.mode == ClipboardMode::Volume {
            return Err(refused("the clipboard holds parts".to_owned()));
        }
        clipboard_placement::paste_objects(self, &clipboard.objects)
    }

    /// `CloneDialog.cpp:85-125` and `Selection::clone`: copy the selection once and paste it
    /// `count` times through the same paste as Paste, then optionally arrange the current plate.
    pub fn clone_objects(
        &mut self,
        selection: &[(usize, usize)],
        count: u32,
        arrange: Option<ArrangeSettings>,
        clipboard: &mut Clipboard,
    ) -> Result<(), SliceError> {
        if count == 0 || count > 1000 {
            return Err(refused("the number of copies is 1 to 1000".to_owned()));
        }
        self.copy_objects(selection, clipboard)?;
        for _ in 0..count {
            self.paste_objects(clipboard)?;
        }
        if let Some(settings) = arrange {
            let plate = self.current_plate;
            self.arrange(ArrangeScope::CurrentPlate(plate), settings)?;
        }
        Ok(())
    }
}
