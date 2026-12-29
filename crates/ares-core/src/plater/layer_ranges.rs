//! Height range edits exposed by the plater session (`GUI_ObjectList.cpp` layers editing).

use crate::SliceError;
use crate::plater::PlaterSession;

impl PlaterSession {
    pub fn layers_editing(&mut self, object: usize) -> Result<bool, SliceError> {
        self.project.layers_editing(object)
    }

    pub fn edit_layer_range_bounds(
        &mut self,
        object: usize,
        range: (f64, f64),
        new_range: (f64, f64),
    ) -> Result<bool, SliceError> {
        self.project
            .edit_layer_range_bounds(object, range, new_range)
    }

    pub fn edit_layer_range_min(
        &mut self,
        object: usize,
        range: (f64, f64),
        min_z: f64,
    ) -> Result<bool, SliceError> {
        self.project.edit_layer_range_min(object, range, min_z)
    }

    pub fn edit_layer_range_max(
        &mut self,
        object: usize,
        range: (f64, f64),
        max_z: f64,
    ) -> Result<bool, SliceError> {
        self.project.edit_layer_range_max(object, range, max_z)
    }

    pub fn edit_layer_range_height(
        &mut self,
        object: usize,
        range: (f64, f64),
        layer_height: f64,
    ) -> Result<bool, SliceError> {
        self.project
            .edit_layer_range_height(object, range, layer_height)
    }

    pub fn add_layer_range_after_current(
        &mut self,
        object: usize,
        current: (f64, f64),
    ) -> Result<bool, SliceError> {
        self.project.add_layer_range_after_current(object, current)
    }

    pub fn delete_layer_range(
        &mut self,
        object: usize,
        range: (f64, f64),
    ) -> Result<bool, SliceError> {
        self.project.delete_layer_range(object, range)
    }

    pub fn delete_all_layer_ranges(&mut self, object: usize) -> Result<bool, SliceError> {
        self.project.delete_all_layer_ranges(object)
    }

    pub fn set_layer_range_option(
        &mut self,
        object: usize,
        range: (f64, f64),
        key: &str,
        value: Option<&str>,
    ) -> Result<(), SliceError> {
        self.project
            .set_layer_range_option(object, range, key, value)
    }

    pub fn reset_layer_range_options(
        &mut self,
        object: usize,
        range: (f64, f64),
    ) -> Result<(), SliceError> {
        self.project.reset_layer_range_options(object, range)
    }

    pub fn copy_layer_ranges(
        &mut self,
        object: usize,
        ranges: Option<&[(f64, f64)]>,
    ) -> Result<(), SliceError> {
        self.project
            .copy_layer_ranges(object, ranges, &mut self.layer_range_clipboard)
    }

    pub fn paste_layer_ranges(&mut self, object: usize) -> Result<bool, SliceError> {
        self.project
            .paste_layer_ranges(object, &self.layer_range_clipboard)
    }

    pub fn layer_range_clipboard_filled(&self) -> bool {
        !self.layer_range_clipboard.is_empty()
    }
}
