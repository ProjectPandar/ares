//! Height range edits (`GUI_ObjectList.cpp`: layers_editing, add_layer_range_after_current,
//! edit_layer_range, del_layer_range, del_layer_from_object, del_layers_from_object, and the
//! range tab's option edits).

use crate::SliceError;
use crate::options::layer_range_accepts;
use crate::project::layer_config_ranges::LayerConfigRange;

use super::Project;

const EPSILON: f64 = 1e-4;

pub(super) type Range = (f64, f64);

pub(super) fn find_range(ranges: &[LayerConfigRange], range: Range) -> Option<usize> {
    ranges
        .iter()
        .position(|item| item.min_z() == range.0 && item.max_z() == range.1)
}

pub(super) fn sort_ranges(ranges: &mut [LayerConfigRange]) {
    ranges.sort_by(|left, right| {
        left.min_z()
            .partial_cmp(&right.min_z())
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                left.max_z()
                    .partial_cmp(&right.max_z())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
}

fn assign_range(ranges: &mut Vec<LayerConfigRange>, range: LayerConfigRange) {
    let bounds = (range.min_z(), range.max_z());
    if let Some(index) = find_range(ranges, bounds) {
        ranges[index] = range;
    } else {
        ranges.push(range);
    }
    sort_ranges(ranges);
}

impl Project {
    fn object_layer_height(&self, object: usize) -> f64 {
        self.objects[object]
            .object_overrides
            .layer_height
            .map_or(self.settings().process.object.layer_height.0, |value| {
                value.0
            })
    }

    fn printer_min_layer_height(&self, extruder: i32) -> f64 {
        let index = usize::try_from((extruder - 1).max(0)).unwrap_or(0);
        self.settings()
            .project
            .print
            .min_layer_height
            .0
            .get(index)
            .map_or(0.0, |value| value.0)
    }

    fn printer_max_layer_height(&self, extruder: i32) -> f64 {
        let index = usize::try_from((extruder - 1).max(0)).unwrap_or(0);
        let print = &self.settings().project.print;
        let max = print
            .max_layer_height
            .0
            .get(index)
            .map_or(0.0, |value| value.0);
        if max >= EPSILON {
            max
        } else {
            0.75 * print
                .nozzle_diameter
                .0
                .get(index)
                .map_or(0.0, |value| value.0)
        }
    }

    fn default_range(&self, object: usize, min_z: f64, max_z: f64) -> LayerConfigRange {
        LayerConfigRange::default_with_bounds(min_z, max_z, self.object_layer_height(object))
    }

    /// `ObjectList::layers_editing` (GUI_ObjectList.cpp:3458-3515): the first range `{0, 2}`
    /// with the object/global layer height and `extruder = 0`. Returns whether a range was added.
    pub(crate) fn layers_editing(&mut self, object: usize) -> Result<bool, SliceError> {
        if self.objects.get(object).is_none() {
            return Err(SliceError::InvalidInput(format!("no object {object}")));
        }
        if !self.objects[object].layer_config_ranges.is_empty() {
            return Ok(false);
        }
        let default = self.default_range(object, 0.0, 2.0);
        self.objects[object].layer_config_ranges.push(default);
        Ok(true)
    }

    /// `ObjectList::edit_layer_range(range, new_range, dont_update_ui)`
    /// (GUI_ObjectList.cpp:4971-5014): moves the range's config to the new bounds.
    pub(crate) fn edit_layer_range_bounds(
        &mut self,
        object: usize,
        range: Range,
        new_range: Range,
    ) -> Result<bool, SliceError> {
        let object_item = self
            .objects
            .get_mut(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("no object {object}")))?;
        if !new_range.0.is_finite() || !new_range.1.is_finite() {
            return Err(SliceError::InvalidInput(
                "range bounds must be finite".into(),
            ));
        }
        let ranges = &mut object_item.layer_config_ranges;
        let mut moved = if let Some(index) = find_range(ranges, range) {
            ranges.remove(index)
        } else {
            LayerConfigRange::empty(range.0, range.1)
        };
        moved.set_bounds(new_range.0, new_range.1);
        if let Some(index) = find_range(ranges, new_range) {
            ranges[index] = moved;
        } else {
            ranges.push(moved);
        }
        sort_ranges(ranges);
        Ok(true)
    }

    /// `ObjectLayers::create_layer` Min Z callback (GUI_ObjectLayers.cpp:110-128).
    pub(crate) fn edit_layer_range_min(
        &mut self,
        object: usize,
        range: Range,
        min_z: f64,
    ) -> Result<bool, SliceError> {
        if (min_z - range.0).abs() < EPSILON {
            return Ok(false);
        }
        let max_z = if min_z < range.1 {
            range.1
        } else {
            min_z + 0.5
        };
        self.edit_layer_range_bounds(object, range, (min_z, max_z))
    }

    /// `ObjectLayers::create_layer` Max Z callback (GUI_ObjectLayers.cpp:141-158).
    pub(crate) fn edit_layer_range_max(
        &mut self,
        object: usize,
        range: Range,
        max_z: f64,
    ) -> Result<bool, SliceError> {
        if (max_z - range.1).abs() < EPSILON || range.0 > max_z {
            return Ok(false);
        }
        self.edit_layer_range_bounds(object, range, (range.0, max_z))
    }

    /// `ObjectList::edit_layer_range(range, layer_height)` (GUI_ObjectList.cpp:4945-4969):
    /// per-extruder printer limits, silent refusal.
    pub(crate) fn edit_layer_range_height(
        &mut self,
        object: usize,
        range: Range,
        layer_height: f64,
    ) -> Result<bool, SliceError> {
        let Some(object_item) = self.objects.get(object) else {
            return Err(SliceError::InvalidInput(format!("no object {object}")));
        };
        let index = match find_range(&object_item.layer_config_ranges, range) {
            Some(index) => index,
            None => {
                // `ranges[range]` default-constructs an empty ModelConfig before the checks.
                self.objects[object]
                    .layer_config_ranges
                    .push(LayerConfigRange::empty(range.0, range.1));
                sort_ranges(&mut self.objects[object].layer_config_ranges);
                find_range(&self.objects[object].layer_config_ranges, range)
                    .expect("inserted range is present")
            }
        };
        let old = self.objects[object].layer_config_ranges[index]
            .layer_height_value()
            .unwrap_or(0.0);
        if (layer_height - old).abs() < EPSILON {
            return Ok(false);
        }
        let extruder = self.objects[object].layer_config_ranges[index].extruder();
        if layer_height < self.printer_min_layer_height(extruder)
            || layer_height > self.printer_max_layer_height(extruder)
        {
            return Ok(false);
        }
        self.objects[object].layer_config_ranges[index].set_layer_height_value(Some(layer_height));
        Ok(true)
    }

    /// `ObjectList::add_layer_range_after_current` (GUI_ObjectList.cpp:4806-4896): append after
    /// the last range, split the next range, or fill the gap, with the same minimum-height limits.
    pub(crate) fn add_layer_range_after_current(
        &mut self,
        object: usize,
        current: Range,
    ) -> Result<bool, SliceError> {
        let layer_height = self.object_layer_height(object);
        let Some(object_item) = self.objects.get(object) else {
            return Err(SliceError::InvalidInput(format!("no object {object}")));
        };
        let ranges = &object_item.layer_config_ranges;
        let Some(index) = find_range(ranges, current) else {
            return Ok(false);
        };
        if index + 1 == ranges.len() {
            let new_range = (current.1, current.1 + 2.0);
            assign_range(
                &mut self.objects[object].layer_config_ranges,
                LayerConfigRange::default_with_bounds(new_range.0, new_range.1, layer_height),
            );
            return Ok(true);
        }
        let next = (ranges[index + 1].min_z(), ranges[index + 1].max_z());
        if current.1 > next.0 {
            return Ok(false);
        }
        if current.1 == next.0 {
            let delta = next.1 - next.0;
            let old_config = ranges[index + 1].clone();
            let old_min = self.printer_min_layer_height(old_config.extruder());
            let new_min = self.printer_min_layer_height(0);
            if delta < old_min + new_min - EPSILON {
                return Ok(false);
            }
            let middle = if new_min > 0.5 * delta {
                next.1 - new_min
            } else {
                next.0 + old_min.max(0.5 * delta)
            };
            let mut right = old_config;
            right.set_bounds(middle, next.1);
            let left = LayerConfigRange::default_with_bounds(current.1, middle, layer_height);
            let ranges = &mut self.objects[object].layer_config_ranges;
            ranges.remove(index + 1);
            assign_range(ranges, right);
            assign_range(ranges, left);
            return Ok(true);
        }
        if next.0 - current.1 >= self.printer_min_layer_height(0) - EPSILON {
            assign_range(
                &mut self.objects[object].layer_config_ranges,
                LayerConfigRange::default_with_bounds(current.1, next.0, layer_height),
            );
            return Ok(true);
        }
        Ok(false)
    }

    /// `ObjectList::del_layer_range` / `del_layer_from_object` (GUI_ObjectList.cpp:4768-4784,
    /// 2988-2999): remove one range. Returns whether it existed.
    pub(crate) fn delete_layer_range(
        &mut self,
        object: usize,
        range: Range,
    ) -> Result<bool, SliceError> {
        let object_item = self
            .objects
            .get_mut(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("no object {object}")))?;
        let Some(index) = find_range(&object_item.layer_config_ranges, range) else {
            return Ok(false);
        };
        object_item.layer_config_ranges.remove(index);
        Ok(true)
    }

    /// `ObjectList::del_layers_from_object` (GUI_ObjectList.cpp:3001-3006).
    pub(crate) fn delete_all_layer_ranges(&mut self, object: usize) -> Result<bool, SliceError> {
        let object_item = self
            .objects
            .get_mut(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("no object {object}")))?;
        let changed = !object_item.layer_config_ranges.is_empty();
        object_item.layer_config_ranges.clear();
        Ok(changed)
    }

    /// `TabPrintModel::on_value_change` for a range (Tab.cpp:4002-4081) and
    /// `TabPrintLayer::notify_changed` (Tab.cpp:4369-4381): set or revert one range option;
    /// reverting `layer_height` restores the object/global value.
    pub(crate) fn set_layer_range_option(
        &mut self,
        object: usize,
        range: Range,
        key: &str,
        value: Option<&str>,
    ) -> Result<(), SliceError> {
        if !layer_range_accepts(key) {
            return Err(SliceError::InvalidInput(format!(
                "{key} is not a height range option"
            )));
        }
        let inherited = self.object_layer_height(object);
        let object_item = self
            .objects
            .get_mut(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("no object {object}")))?;
        let Some(index) = find_range(&object_item.layer_config_ranges, range) else {
            return Err(SliceError::InvalidInput("no height range".into()));
        };
        let config = &mut object_item.layer_config_ranges[index];
        match value {
            Some(value) => config.set_option(key, value)?,
            None if key == "layer_height" => {
                config.erase_option("layer_height");
                config.set_layer_height_value(Some(inherited));
            }
            None => config.erase_option(key),
        }
        if config.layer_height_value().is_none() {
            config.set_layer_height_value(Some(inherited));
        }
        Ok(())
    }

    /// `TabPrintModel::reset_model_config` for a range (Tab.cpp:3952-3965), then
    /// `TabPrintLayer::notify_changed` restores `layer_height`.
    pub(crate) fn reset_layer_range_options(
        &mut self,
        object: usize,
        range: Range,
    ) -> Result<(), SliceError> {
        let inherited = self.object_layer_height(object);
        let object_item = self
            .objects
            .get_mut(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("no object {object}")))?;
        let Some(index) = find_range(&object_item.layer_config_ranges, range) else {
            return Err(SliceError::InvalidInput("no height range".into()));
        };
        let config = &mut object_item.layer_config_ranges[index];
        let keys = config.option_tokens()?;
        for key in keys.keys() {
            if layer_range_accepts(key) {
                config.erase_option(key);
            }
        }
        config.set_layer_height_value(Some(inherited));
        Ok(())
    }
}
