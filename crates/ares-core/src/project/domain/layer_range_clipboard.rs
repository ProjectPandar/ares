//! Height range clipboard (`ObjectList::copy_layers_to_clipboard` and
//! `paste_layers_into_list`, GUI_ObjectList.cpp:1340-1396).

use crate::SliceError;
use crate::project::layer_config_ranges::LayerConfigRange;

use super::Project;
use super::layer_ranges::{Range, find_range, sort_ranges};

impl Project {
    /// `ObjectList::copy_layers_to_clipboard`: `None` copies all ranges (the Layers root),
    /// `Some` adds/replaces the selected ranges in the clipboard.
    pub(crate) fn copy_layer_ranges(
        &self,
        object: usize,
        selected: Option<&[Range]>,
        clipboard: &mut Vec<LayerConfigRange>,
    ) -> Result<(), SliceError> {
        let object_item = self
            .objects
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("no object {object}")))?;
        let Some(selected) = selected else {
            if !object_item.layer_config_ranges.is_empty() {
                clipboard.clear();
                clipboard.extend(object_item.layer_config_ranges.iter().cloned());
            }
            return Ok(());
        };
        for range in selected {
            let Some(index) = find_range(&object_item.layer_config_ranges, *range) else {
                continue;
            };
            let item = object_item.layer_config_ranges[index].clone();
            if let Some(existing) = find_range(clipboard, *range) {
                clipboard[existing] = item;
            } else {
                clipboard.push(item);
            }
        }
        Ok(())
    }

    /// `ObjectList::paste_layers_into_list`: `std::map::emplace` keeps an existing equal
    /// range and adds the clipboard's other ranges.
    pub(crate) fn paste_layer_ranges(
        &mut self,
        object: usize,
        clipboard: &[LayerConfigRange],
    ) -> Result<bool, SliceError> {
        if clipboard.is_empty() {
            return Ok(false);
        }
        let object_item = self
            .objects
            .get_mut(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("no object {object}")))?;
        for range in clipboard {
            if find_range(
                &object_item.layer_config_ranges,
                (range.min_z(), range.max_z()),
            )
            .is_none()
            {
                object_item.layer_config_ranges.push(range.clone());
            }
        }
        sort_ranges(&mut object_item.layer_config_ranges);
        Ok(true)
    }
}
