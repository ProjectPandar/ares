//! Part clipboard and part deletion (`Selection.cpp:2107-2186`, `:3224-3291`, `:1893-1996`;
//! `docs/architecture/2026-12-25-plater-paste-parts.md`).

use std::collections::{BTreeMap, BTreeSet};

use super::PlaterSession;
use super::clipboard::{Clipboard, ClipboardMode, refused};
use super::plate_list::InstanceKey;
use super::selection::{
    ensure_on_bed, instance_bounding_box, instance_transform, parts_bounding_box,
};
use super::transformation::{get_offset, without_offset};
use crate::project::PartPlacement;
use crate::{Point3d, ProjectObject, ProjectVolumeType, SliceError, Transform3d};

/// The parts selected in each instance (`Selection::m_cache.content` with `m_list`).
type SelectedParts = BTreeMap<InstanceKey, BTreeSet<usize>>;

/// What `Selection::update_type` (`Selection.cpp:2309-2449`) makes of a selection of parts.
#[derive(PartialEq)]
enum SelectionType {
    /// Whole objects or instances: the selection goes to Instance mode.
    Full,
    /// Solids alone or modifiers alone of one instance.
    Volumes,
    Mixed,
}

fn selection_type(session: &PlaterSession, selected: &SelectedParts) -> SelectionType {
    let objects = session.project.objects();
    let whole = selected
        .iter()
        .all(|(&(object, _), parts)| parts.len() == objects[object].volumes().len());
    let touched: BTreeSet<usize> = selected.keys().map(|&(object, _)| object).collect();
    let every_instance = touched
        .iter()
        .map(|&object| objects[object].instances().len())
        .sum::<usize>()
        == selected.len();
    if whole && (touched.len() == 1 || every_instance) {
        return SelectionType::Full;
    }
    let mut instances = selected.iter();
    if let (Some((&(object, _), parts)), None) = (instances.next(), instances.next()) {
        let modifiers = parts
            .iter()
            .filter(|&&part| {
                objects[object].volumes()[part].volume_type() != ProjectVolumeType::ModelPart
            })
            .count();
        if modifiers == 0 || modifiers == parts.len() {
            return SelectionType::Volumes;
        }
    }
    SelectionType::Mixed
}

/// Eigen's `isApprox` with the `double` precision 1e-12.
fn is_approx(left: Transform3d, right: Transform3d) -> bool {
    let (left, right) = (left.to_column_major(), right.to_column_major());
    let norm = |matrix: [f64; 16]| matrix.iter().map(|value| value * value).sum::<f64>();
    let difference = norm(std::array::from_fn(|index| left[index] - right[index]));
    difference <= 1e-24 * norm(left).min(norm(right))
}

impl PlaterSession {
    fn grouped_parts(
        &self,
        selection: &[(usize, usize, usize)],
    ) -> Result<SelectedParts, SliceError> {
        if selection.is_empty() {
            return Err(refused("no parts selected".to_owned()));
        }
        let mut selected = SelectedParts::new();
        for &(object, instance, volume) in selection {
            self.check(object, instance)?;
            if volume >= self.project.objects()[object].volumes().len() {
                return Err(refused(format!("no volume {volume} of object {object}")));
            }
            selected
                .entry((object, instance))
                .or_default()
                .insert(volume);
        }
        Ok(selected)
    }

    /// `Selection::copy_to_clipboard` of parts: per object, the parts selected in its first
    /// selected instance. A selection of whole objects or instances is copied as such.
    pub fn copy_parts(
        &self,
        selection: &[(usize, usize, usize)],
        clipboard: &mut Clipboard,
    ) -> Result<(), SliceError> {
        let selected = self.grouped_parts(selection)?;
        if selection_type(self, &selected) == SelectionType::Full {
            return self.copy_objects(&selected.into_keys().collect::<Vec<_>>(), clipboard);
        }
        let mut objects = BTreeMap::<usize, (Vec<usize>, BTreeSet<usize>)>::new();
        for ((object, instance), parts) in selected {
            objects
                .entry(object)
                .or_insert_with(|| (Vec::new(), parts))
                .0
                .push(instance);
        }
        clipboard.mode = ClipboardMode::Volume;
        clipboard.objects = objects
            .into_iter()
            .map(|(object, (instances, parts))| {
                self.project.clipboard_volumes(object, &instances, parts)
            })
            .collect();
        Ok(())
    }

    /// `Selection::cut_to_clipboard`: the copy stays when the deletion is refused.
    pub fn cut_parts(
        &mut self,
        selection: &[(usize, usize, usize)],
        clipboard: &mut Clipboard,
    ) -> Result<(), SliceError> {
        self.copy_parts(selection, clipboard)?;
        self.delete_volumes(selection)
    }

    /// `Selection::erase` (`Selection.cpp:1893-1996`) of parts: whole objects and instances go as
    /// such, and so does every touched instance of a `Mixed` selection when the object has
    /// several; other parts go from the highest index down to the first refusal
    /// (`ObjectList::delete_from_model_and_list`, `GUI_ObjectList.cpp:4490-4558`).
    pub fn delete_volumes(
        &mut self,
        selection: &[(usize, usize, usize)],
    ) -> Result<(), SliceError> {
        let selected = self.grouped_parts(selection)?;
        let selection_type = selection_type(self, &selected);
        let mut objects = BTreeMap::<usize, SelectedParts>::new();
        for (key, parts) in selected {
            objects.entry(key.0).or_default().insert(key, parts);
        }
        for (object, selected) in objects.into_iter().rev() {
            let item = &self.project.objects()[object];
            let whole = selected
                .values()
                .all(|parts| parts.len() == item.volumes().len());
            if whole || selection_type == SelectionType::Mixed && item.instances().len() > 1 {
                self.delete_selection(&selected.into_keys().collect::<Vec<_>>())?;
                continue;
            }
            for part in selected.into_values().flatten().rev() {
                self.delete_part(object, part)?;
            }
        }
        Ok(())
    }

    /// `ObjectList::remove` (`GUI_ObjectList.cpp:4660-4713`), the Delete key of the object list,
    /// for part rows: from the top, past a refusal, until an object has one volume and so no part
    /// rows. Returns the first refusal.
    pub fn remove_parts(&mut self, selection: &[(usize, usize, usize)]) -> Result<(), SliceError> {
        let mut objects = BTreeMap::<usize, BTreeSet<usize>>::new();
        for ((object, _), parts) in self.grouped_parts(selection)? {
            objects.entry(object).or_default().extend(parts);
        }
        objects
            .into_iter()
            .map(|(object, parts)| self.remove_object_parts(object, parts))
            .fold(Ok(()), Result::and)
    }

    fn remove_object_parts(
        &mut self,
        object: usize,
        parts: BTreeSet<usize>,
    ) -> Result<(), SliceError> {
        let mut result = Ok(());
        let mut removed = 0;
        for part in parts {
            if self.project.objects()[object].volumes().len() == 1 {
                break;
            }
            match self.delete_part(object, part - removed) {
                Ok(()) => removed += 1,
                refusal => result = result.and(refusal),
            }
        }
        result
    }

    /// `ObjectList::del_subobject_from_object` (`GUI_ObjectList.cpp:2998-3057`) of a part.
    fn delete_part(&mut self, object: usize, part: usize) -> Result<(), SliceError> {
        let item = &self.project.objects()[object];
        let kind = item.volumes()[part].volume_type();
        let solids = item
            .volumes()
            .iter()
            .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
            .count();
        if kind == ProjectVolumeType::ModelPart && solids == 1 {
            return Err(refused(
                "Deleting the last solid part is not allowed.".to_owned(),
            ));
        }
        if item.is_cut()
            && matches!(
                kind,
                ProjectVolumeType::ModelPart | ProjectVolumeType::NegativeVolume
            )
        {
            return Err(refused(
                "This action will break a cut correspondence.\n\
                 After that, model consistency can't be guaranteed.\n\n\
                 To manipulate with solid parts or negative volumes you have to invalidate cut \
                 information first."
                    .to_owned(),
            ));
        }
        self.project.delete_volume(object, part)?;
        self.changed_parts(object);
        Ok(())
    }

    /// `Selection::paste_volumes_from_clipboard` (`Selection.cpp:3224-3291`) into the selected
    /// instance.
    pub fn paste_parts(
        &mut self,
        object: usize,
        instance: usize,
        clipboard: &Clipboard,
    ) -> Result<(), SliceError> {
        self.check(object, instance)?;
        let (ClipboardMode::Volume, Some(source)) = (clipboard.mode, clipboard.objects.first())
        else {
            return Err(refused("the clipboard holds no parts".to_owned()));
        };
        let placement = self.paste_placement((object, instance), source)?;
        self.project
            .paste_volumes(object, source.volumes(), placement);
        self.changed_parts(object);
        Ok(())
    }

    /// None for parts of the same file at the same instance matrix (`:3240-3277`).
    fn paste_placement(
        &self,
        key: InstanceKey,
        source: &ProjectObject,
    ) -> Result<Option<PartPlacement>, SliceError> {
        let destination = instance_transform(&self.project, key);
        let matrix = without_offset(destination);
        if source.input_file() == self.project.objects()[key.0].input_file()
            && is_approx(without_offset(source.instances()[0].transform()), matrix)
        {
            return Ok(None);
        }
        let inverse = matrix
            .try_inverse_affine()
            .ok_or_else(|| refused("the instance matrix has no inverse".to_owned()))?;
        let (min, max) = parts_bounding_box(source.volumes());
        let (instance_min, instance_max) = instance_bounding_box(&self.project, key);
        let corner = [instance_max[0], instance_min[1], instance_min[2]];
        let offset = get_offset(destination);
        let [x, y, z] =
            std::array::from_fn(|axis| corner[axis] + 0.5 * (max[axis] - min[axis]) - offset[axis]);
        let target = inverse.transform_point(Point3d::new(x, y, z));
        let center = std::array::from_fn(|axis| 0.5 * (min[axis] + max[axis]));
        Ok(Some(PartPlacement {
            center,
            target: [target.x, target.y, target.z],
        }))
    }

    /// `ensure_on_bed` and the plate update after an object's parts changed.
    fn changed_parts(&mut self, object: usize) {
        ensure_on_bed(&mut self.project, object);
        self.finish_parts_edit(object);
    }
}
