use crate::SliceError;

pub(crate) fn check_axis(axis: usize) -> Result<usize, SliceError> {
    if axis < 3 {
        Ok(axis)
    } else {
        Err(SliceError::InvalidInput(format!("no axis {axis}")))
    }
}
