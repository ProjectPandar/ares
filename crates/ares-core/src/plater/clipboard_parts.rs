//! Part clipboard and volume erase (`Selection.cpp:2107-2186`, `:3224-3291`,
//! `:1893-1996`; `docs/architecture/2026-12-25-plater-paste-parts.md`).

use std::collections::{BTreeMap, BTreeSet};

use super::PlaterSession;
use super::clipboard::{Clipboard, ClipboardMode, refused};
use super::session::Model;
use crate::SliceError;

fn validate_parts(
    session: &PlaterSession,
    selection: &[(usize, usize, usize)],
) -> Result<BTreeMap<usize, BTreeMap<usize, BTreeSet<usize>>>, SliceError> {
    if selection.is_empty() {
        return Err(refused("no volumes selected".to_owned()));
    }
    let mut grouped = BTreeMap::<usize, BTreeMap<usize, BTreeSet<usize>>>::new();
    for &(object, instance, volume) in selection {
        let item = session
            .project
            .objects()
            .get(object)
            .ok_or_else(|| refused(format!("there is no object {object}")))?;
        if instance >= item.instances().len() {
            return Err(refused(format!(
                "no instance {instance} of object {object}"
            )));
        }
        if volume >= item.volumes().len() {
            return Err(refused(format!("no volume {volume} of object {object}")));
        }
        grouped
            .entry(object)
            .or_default()
            .entry(instance)
            .or_default()
            .insert(volume);
    }
    Ok(grouped)
}

fn finish_volume_edit(session: &mut PlaterSession, object: usize) {
    let id = session.project.objects()[object].id();
    if !session.split_objects.contains(&id) {
        session.split_objects.push(id);
    }
    let keys = (0..session.project.objects()[object].instances().len())
        .map(|instance| (object, instance))
        .collect::<Vec<_>>();
    for key in keys {
        session
            .plates
            .notify_instance_update(&Model(&mut session.project), key);
    }
}

fn finish_volume_edits(session: &mut PlaterSession, objects: BTreeSet<usize>) {
    for object in objects {
        finish_volume_edit(session, object);
    }
}

impl PlaterSession {
    /// `Selection::copy_to_clipboard` in Volume mode: selected volume rows of the first
    /// selected instance of each object replace the clipboard; no model change.
    pub fn copy_parts(
        &self,
        selection: &[(usize, usize, usize)],
        clipboard: &mut Clipboard,
    ) -> Result<(), SliceError> {
        let grouped = validate_parts(self, selection)?;
        let mut objects = Vec::new();
        for (object, instances) in grouped {
            let first_instance = *instances.keys().next().unwrap();
            let volumes = instances
                .get(&first_instance)
                .into_iter()
                .flatten()
                .copied()
                .collect::<Vec<_>>();
            if volumes.is_empty() {
                continue;
            }
            let selected_instances = instances.keys().copied().collect::<Vec<_>>();
            objects.push(
                self.project
                    .clipboard_volumes(object, &selected_instances, &volumes),
            );
        }
        clipboard.mode = ClipboardMode::Volume;
        clipboard.objects = objects;
        Ok(())
    }

    /// `Plater::cut_selection_to_clipboard` in Volume mode: copy, then erase the selected
    /// volume rows (`Selection::erase` final branch).
    pub fn cut_parts(
        &mut self,
        selection: &[(usize, usize, usize)],
        clipboard: &mut Clipboard,
    ) -> Result<(), SliceError> {
        self.copy_parts(selection, clipboard)?;
        self.delete_volumes(selection)
    }

    /// `Selection::erase` (`Selection.cpp:1893-1996`) for selected volume rows: delete items
    /// highest object/volume first, stopping at the last-solid refusal after any already
    /// deleted items, and ensure the result is not below the bed.
    pub fn delete_volumes(
        &mut self,
        selection: &[(usize, usize, usize)],
    ) -> Result<(), SliceError> {
        validate_parts(self, selection)?;
        let mut items = selection
            .iter()
            .map(|&(object, _, volume)| (object, volume))
            .collect::<Vec<_>>();
        items.sort_unstable();
        items.dedup();
        let mut changed = BTreeSet::new();
        for (object, volume) in items.into_iter().rev() {
            if let Err(error) = self.project.delete_volume(object, volume) {
                finish_volume_edits(self, changed);
                return Err(error);
            }
            changed.insert(object);
        }
        finish_volume_edits(self, changed);
        Ok(())
    }

    /// `Selection::paste_volumes_from_clipboard` (`Selection.cpp:3224-3291`) into the
    /// selected destination object/instance.
    pub fn paste_parts(
        &mut self,
        object: usize,
        instance: usize,
        clipboard: &Clipboard,
    ) -> Result<(), SliceError> {
        if clipboard.mode != ClipboardMode::Volume {
            return Err(refused("the clipboard does not hold parts".to_owned()));
        }
        let source = clipboard
            .objects
            .first()
            .ok_or_else(|| refused("the clipboard is empty".to_owned()))?;
        self.project
            .paste_clipboard_volumes(object, instance, source)?;
        finish_volume_edit(self, object);
        Ok(())
    }
}
