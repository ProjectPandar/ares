//! Slicing-cache payload (`Print.cpp:5987-6915`).

mod capture;
mod config_hash;
mod config_hash_fields;
mod error;
mod json;
mod model;
mod probe;
mod read;
mod to_chars;
mod write;

pub(in crate::project_slice) use capture::capture;
pub use error::{SliceDataError, SliceDataFormat};
pub use model::{SliceDataLoad, SliceDataObject};
pub(in crate::project_slice) use probe::probe_plate;
pub use write::export_slicedata;

impl super::source::SlicedPlate {
    pub fn encoded_slicedata(&self, tab: bool) -> Result<Vec<(u64, Vec<u8>)>, crate::SliceError> {
        let format = if tab {
            SliceDataFormat::Tab
        } else {
            SliceDataFormat::Compact
        };
        self.slicedata
            .iter()
            .map(|object| encode_object(object, format).map(|bytes| (object.identify_id, bytes)))
            .collect()
    }

    pub(crate) fn set_slicedata(&mut self, objects: Vec<SliceDataObject>) {
        self.slicedata = objects;
    }
}

pub(in crate::project_slice) fn snapshot(
    ordered: &crate::project_slice::island_print_order::PreparedPostIslandPrintOrder,
    target: &mut Option<&mut crate::project_slice::source::SlicedPlate>,
    context: &crate::SlicerContext<'_>,
) -> Result<(), crate::SliceError> {
    if context.capture_slicedata
        && let Some(sliced_plate) = target.as_deref_mut()
    {
        let objects = capture(ordered)?;
        sliced_plate.set_slicedata(objects);
    }
    Ok(())
}

pub(in crate::project_slice) fn encode_object(
    object: &SliceDataObject,
    format: SliceDataFormat,
) -> Result<Vec<u8>, crate::SliceError> {
    export_slicedata(object, format).map_err(|error| match error {
        SliceDataError::UnsupportedSupportLayers | SliceDataError::UnsupportedBridgeEdges => {
            crate::SliceError::UnsupportedProjectFeature(error.to_string())
        }
        SliceDataError::NonFinite(_) => crate::SliceError::InvalidInput(error.to_string()),
        _ => crate::SliceError::SliceData(error),
    })
}
