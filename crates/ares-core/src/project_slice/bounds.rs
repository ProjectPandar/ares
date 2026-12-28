use crate::{ProjectObject, ProjectVolumeType, SliceError};

pub(super) fn object_height(object: &ProjectObject) -> Result<f64, SliceError> {
    let instance_transform = object.instances()[0].transform();
    let mut bounds: Option<(f64, f64)> = None;

    for volume in object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
    {
        let transform = instance_transform.then(volume.transform());
        for &vertex in volume.mesh().vertices() {
            let transformed = transform.transform_point(vertex);
            if !transformed.x.is_finite()
                || !transformed.y.is_finite()
                || !transformed.z.is_finite()
            {
                return invalid_bounds();
            }
            bounds = Some(
                bounds.map_or((transformed.z, transformed.z), |(min_z, max_z)| {
                    (min_z.min(transformed.z), max_z.max(transformed.z))
                }),
            );
        }
    }

    // PrintObject.cpp:4467 passes model_object()->max_z() without rejecting
    // sunken objects (max_z <= 0.0), so PrintObjectSlice.cpp:958-960 reports
    // "No layers were detected." when no slices survive above the bed.
    let Some((_min_z, max_z)) = bounds else {
        return invalid_bounds();
    };
    Ok(max_z)
}

fn invalid_bounds<T>() -> Result<T, SliceError> {
    Err(SliceError::InvalidInput(
        "project-object Z bounds require finite model-part vertices".to_owned(),
    ))
}
