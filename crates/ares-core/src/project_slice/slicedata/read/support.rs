use serde_json::Value;

use crate::project_slice::slicedata::{
    error::SliceDataError,
    model::{SliceDataSupportLayer, SliceDataTarget},
};

use super::{entity_collection, expolygon_array, field, int, object, read_layer, usize_value};

pub(super) fn read_support_layer(
    value: &Value,
    target: &SliceDataTarget,
    index: usize,
) -> Result<SliceDataSupportLayer, SliceDataError> {
    let obj = object(value, "support_layer")?;
    let layer = read_layer(value, target, index)?;
    let interface_id = usize_value(field(obj, "interface_id")?, "interface_id")?;
    let support_type = int(field(obj, "support_type")?, "support_type")?;
    let support_islands = expolygon_array(obj, "support_islands")?;
    let support_fills = entity_collection(field(obj, "support_fills")?, "support_fills")?;
    Ok(SliceDataSupportLayer {
        layer,
        interface_id,
        support_type,
        support_islands,
        support_fills,
    })
}
