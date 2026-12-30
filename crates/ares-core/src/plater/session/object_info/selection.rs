//! `ObjectList::update_selections_on_canvas` (`GUI_ObjectList.cpp:5287-5401`)
//! and `Selection::update_type` (`Selection.cpp:2317-2543`).

use std::collections::{BTreeMap, BTreeSet};

use super::super::PlaterSession;
use crate::SliceError;
use crate::project::{ProjectObject, ProjectVolumeType};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SelectionMode {
    Volume,
    Instance,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SelectionKind {
    Empty,
    SingleModifier,
    MultipleModifier,
    SingleVolume,
    MultipleVolume,
    SingleFullObject,
    MultipleFullObject,
    SingleFullInstance,
    MultipleFullInstance,
    Mixed,
}

#[derive(Clone, Copy)]
pub(super) struct SelectedVolume {
    pub(super) object: usize,
    pub(super) instance: usize,
    pub(super) volume: usize,
    pub(super) is_modifier: bool,
}

pub(super) struct SelectionState {
    pub(super) volumes: Vec<SelectedVolume>,
    pub(super) content: BTreeMap<usize, BTreeSet<usize>>,
    pub(super) kind: SelectionKind,
    pub(super) mode: SelectionMode,
}

impl SelectionState {
    pub(super) fn single_object(&self) -> Option<usize> {
        if self.content.len() != 1 {
            return None;
        }
        self.content.keys().next().copied()
    }

    pub(super) fn single_instance(&self) -> Option<usize> {
        if self.content.len() != 1 {
            return None;
        }
        let instances = self.content.values().next()?;
        if instances.len() != 1 {
            return None;
        }
        instances.iter().next().copied()
    }
}

struct SelectionAccumulator {
    seen: BTreeSet<(usize, usize, usize)>,
    volumes: Vec<SelectedVolume>,
}

impl SelectionAccumulator {
    fn push(&mut self, object_idx: usize, object: &ProjectObject, instance: usize, volume: usize) {
        if !self.seen.insert((object_idx, instance, volume)) {
            return;
        }
        let item = &object.volumes()[volume];
        self.volumes.push(SelectedVolume {
            object: object_idx,
            instance,
            volume,
            is_modifier: item.volume_type() != ProjectVolumeType::ModelPart,
        });
    }
}

impl PlaterSession {
    pub(super) fn selection_state(
        &self,
        selection: &[super::ObjectInfoSelection],
    ) -> Result<SelectionState, SliceError> {
        let mut mode = SelectionMode::Volume;
        let mut accumulator = SelectionAccumulator {
            seen: BTreeSet::new(),
            volumes: Vec::new(),
        };
        for item in selection {
            if item.volume.is_none() {
                mode = SelectionMode::Instance;
            }
            let object = self.object(item.object)?;
            for (instance, volume) in selection_targets(item, object)? {
                accumulator.push(item.object, object, instance, volume);
            }
        }
        let mut content: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for volume in &accumulator.volumes {
            content
                .entry(volume.object)
                .or_default()
                .insert(volume.instance);
        }
        let kind = self.classify_selection(&accumulator.volumes, &content, &mut mode)?;
        Ok(SelectionState {
            volumes: accumulator.volumes,
            content,
            kind,
            mode,
        })
    }

    fn classify_selection(
        &self,
        volumes: &[SelectedVolume],
        content: &BTreeMap<usize, BTreeSet<usize>>,
        mode: &mut SelectionMode,
    ) -> Result<SelectionKind, SliceError> {
        if volumes.is_empty() {
            return Ok(SelectionKind::Empty);
        }
        if volumes.len() == 1 {
            return self.classify_one(volumes[0], mode);
        }
        if content.len() == 1 {
            return self.classify_single_object(volumes, content, mode);
        }
        let mut sels_cntr = 0;
        for &object_idx in content.keys() {
            let object = self.object(object_idx)?;
            sels_cntr += object.volumes().len() * object.instances().len();
        }
        if sels_cntr == volumes.len() {
            *mode = SelectionMode::Instance;
            return Ok(SelectionKind::MultipleFullObject);
        }
        Ok(SelectionKind::Mixed)
    }

    fn classify_one(
        &self,
        first: SelectedVolume,
        mode: &mut SelectionMode,
    ) -> Result<SelectionKind, SliceError> {
        if first.is_modifier {
            return Ok(SelectionKind::SingleModifier);
        }
        let object = self.object(first.object)?;
        let volumes_count = object.volumes().len();
        let instances_count = object.instances().len();
        if volumes_count * instances_count == 1 {
            *mode = SelectionMode::Instance;
            return Ok(SelectionKind::SingleFullObject);
        }
        if volumes_count == 1 {
            *mode = SelectionMode::Instance;
            return Ok(SelectionKind::SingleFullInstance);
        }
        Ok(SelectionKind::SingleVolume)
    }

    fn classify_single_object(
        &self,
        volumes: &[SelectedVolume],
        content: &BTreeMap<usize, BTreeSet<usize>>,
        mode: &mut SelectionMode,
    ) -> Result<SelectionKind, SliceError> {
        let (&object_idx, instances) = content.iter().next().expect("one content object");
        let object = self.object(object_idx)?;
        let model_volumes_count = object.volumes().len();
        let instances_count = object.instances().len();
        let selected_instances_count = instances.len();
        let sel_count = volumes.len();
        if model_volumes_count * instances_count == sel_count {
            *mode = SelectionMode::Instance;
            return Ok(SelectionKind::SingleFullObject);
        }
        if selected_instances_count == 1 {
            return self.classify_single_instance(volumes, model_volumes_count, mode);
        }
        if selected_instances_count > 1
            && selected_instances_count * model_volumes_count == sel_count
        {
            *mode = SelectionMode::Instance;
            return Ok(SelectionKind::MultipleFullInstance);
        }
        Ok(SelectionKind::Mixed)
    }

    fn classify_single_instance(
        &self,
        volumes: &[SelectedVolume],
        model_volumes_count: usize,
        mode: &mut SelectionMode,
    ) -> Result<SelectionKind, SliceError> {
        if model_volumes_count == volumes.len() {
            *mode = SelectionMode::Instance;
            return Ok(SelectionKind::SingleFullInstance);
        }
        let modifiers_count = volumes.iter().filter(|volume| volume.is_modifier).count();
        if modifiers_count == 0 {
            return Ok(SelectionKind::MultipleVolume);
        }
        if modifiers_count == volumes.len() {
            return Ok(SelectionKind::MultipleModifier);
        }
        Ok(SelectionKind::Mixed)
    }

    /// `Selection::is_single_full_instance` (`Selection.cpp:852-881`).
    pub(super) fn is_single_full_instance(
        &self,
        state: &SelectionState,
    ) -> Result<bool, SliceError> {
        if state.kind == SelectionKind::SingleFullInstance {
            return Ok(true);
        }
        if state.kind == SelectionKind::SingleFullObject {
            return Ok(state.single_instance().is_some());
        }
        if state.volumes.is_empty() {
            return Ok(false);
        }
        let Some(object_idx) = state.single_object() else {
            return Ok(false);
        };
        let instance_idx = state.volumes[0].instance;
        let mut volumes_idxs = BTreeSet::new();
        for volume in &state.volumes {
            if volume.object != object_idx || volume.instance != instance_idx {
                return Ok(false);
            }
            volumes_idxs.insert(volume.volume);
        }
        Ok(self.object(object_idx)?.volumes().len() == volumes_idxs.len())
    }
}

fn selection_targets(
    item: &super::ObjectInfoSelection,
    object: &ProjectObject,
) -> Result<Vec<(usize, usize)>, SliceError> {
    let volumes = object.volumes().len();
    if let Some(volume) = item.volume {
        if volume >= volumes {
            return Err(SliceError::InvalidInput(format!(
                "there is no volume {volume}"
            )));
        }
        let instance = item.instance.unwrap_or(0);
        if instance >= object.instances().len() {
            return Err(SliceError::InvalidInput(format!(
                "there is no instance {instance}"
            )));
        }
        return Ok(vec![(instance, volume)]);
    }
    if let Some(instance) = item.instance {
        if instance >= object.instances().len() {
            return Err(SliceError::InvalidInput(format!(
                "there is no instance {instance}"
            )));
        }
        return Ok((0..volumes).map(|volume| (instance, volume)).collect());
    }
    let mut targets = Vec::new();
    for instance in 0..object.instances().len() {
        for volume in 0..volumes {
            targets.push((instance, volume));
        }
    }
    Ok(targets)
}
