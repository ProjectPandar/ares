use super::super::super::super::{
    Transform3d,
    model_settings::{ObjectSettings, PartSettings},
};

pub(super) fn safe_name(name: &str) -> bool {
    !name.contains(['/', '\\', '\0'])
}

pub(super) fn supports_build_transform(
    object: &crate::ProjectObject,
    settings: &ObjectSettings,
    transform: Transform3d,
    sliced_route: bool,
) -> bool {
    let (volumes, parts) = (object.volumes(), settings.parts.as_slice());
    if volumes.is_empty() || volumes.len() != parts.len() {
        return false;
    }
    // The sliced route keeps its single-part admission; multipart affine
    // instances are admitted on the unsliced route only.
    if sliced_route && volumes.len() != 1 {
        return false;
    }
    // bbs_3mf.cpp:8324-8326,8395-8400: the writer emits each object's and
    // volume's config keys on both routes; admission does not depend on them.
    // On the unsliced route a single volume's offset is folded into the
    // build matrices by the writer projection (bbs_3mf.cpp:2337-2358) and
    // the source matrix is written back verbatim (bbs_3mf.cpp:8362-8375),
    // so neither transform has to start at identity there. Several volumes
    // are never folded (bbs_3mf.cpp:2341); their component and source
    // matrices are written back verbatim on the unsliced route
    // (bbs_3mf.cpp:7555,8362-8375), linear parts included. The sliced
    // route keeps the exact-identity admission for one part (multipart
    // affine instances are already refused above).
    let volume_identity = |volume: &crate::ProjectVolume| {
        if volumes.len() == 1 {
            !sliced_route
                || (volume.transform() == Transform3d::IDENTITY
                    && volume.source_transform() == Transform3d::IDENTITY)
        } else {
            !sliced_route
                || (volume.transform().without_translation() == Transform3d::IDENTITY
                    && volume.source_transform().without_translation() == Transform3d::IDENTITY)
        }
    };
    settings
        .auto_drop
        .as_deref()
        .is_none_or(|value| value == "1")
        && settings.module.is_empty()
        && volumes.iter().zip(parts).all(|(volume, part)| {
            volume_identity(volume)
                && safe_name(volume.name())
                && part.id == volume.id()
                && !part.has_parametric_shape
                && supported_provenance(part)
        })
        && native_invertible_affine(transform)
}

fn supported_provenance(part: &PartSettings) -> bool {
    let mut filename = None;
    let [mut object, mut volume, mut x, mut y, mut z] = [false; 5];
    for entry in &part.retained_metadata {
        let value = entry.value.as_str();
        let (seen, valid) = match entry.key.as_str() {
            "name" | "matrix" => continue,
            "source_file" => {
                if filename.replace(value).is_some() {
                    return false;
                }
                continue;
            }
            "source_object_id" => (&mut object, value.parse::<i32>().is_ok()),
            "source_volume_id" => (&mut volume, value.parse::<i32>().is_ok()),
            "source_offset_x" => (&mut x, value.parse::<f32>().is_ok_and(f32::is_finite)),
            "source_offset_y" => (&mut y, value.parse::<f32>().is_ok_and(f32::is_finite)),
            "source_offset_z" => (&mut z, value.parse::<f32>().is_ok_and(f32::is_finite)),
            _ => return false,
        };
        if *seen || !valid {
            return false;
        }
        *seen = true;
    }
    filename.is_none_or(str::is_empty) || (object && volume && x && y && z)
}

// bbs_3mf.cpp:4464–4472, Eigen FullPivLU.h:321–342,489–539.
fn native_invertible_affine(transform: Transform3d) -> bool {
    let matrix = transform.as_matrix();
    if !matrix.iter().flatten().all(|value| value.is_finite()) {
        return false;
    }
    let mut lu: [[f64; 3]; 3] = [0, 1, 2].map(|col| [0, 1, 2].map(|row| matrix[row][col]));
    let mut pivots = [0.0; 3];
    for (k, magnitude) in pivots.iter_mut().enumerate() {
        let (row, col, score) = largest_pivot(&lu, k);
        *magnitude = score;
        if score == 0.0 || !score.is_finite() {
            return false;
        }
        for column in &mut lu {
            column.swap(k, row);
        }
        lu.swap(k, col);
        let (pivot_column, trailing) = lu[k..].split_first_mut().unwrap();
        let pivot = pivot_column[k];
        for value in &mut pivot_column[k + 1..] {
            *value /= pivot;
        }
        for column in trailing {
            let factor = column[k];
            for (value, multiplier) in column[k + 1..].iter_mut().zip(&pivot_column[k + 1..]) {
                *value -= multiplier * factor;
            }
        }
    }
    let cutoff = pivots.into_iter().reduce(f64::max).unwrap() * (3.0 * f64::EPSILON);
    pivots.into_iter().all(|pivot| pivot > cutoff)
}

fn largest_pivot(lu: &[[f64; 3]; 3], start: usize) -> (usize, usize, f64) {
    // Eigen visits each remaining corner in column-major order, keeping the first tie.
    let mut best = (start, start, lu[start][start].abs());
    for (col, column) in lu.iter().enumerate().skip(start) {
        for (row, coefficient) in column.iter().enumerate().skip(start) {
            let score = coefficient.abs();
            if score > best.2 {
                best = (row, col, score);
            }
        }
    }
    best
}

fn transform_offset(transform: Transform3d) -> [f64; 3] {
    let column_major = transform.to_column_major();
    [column_major[12], column_major[13], column_major[14]]
}

fn with_transform_offset(transform: Transform3d, offset: [f64; 3]) -> Transform3d {
    let mut rows = *transform.as_matrix();
    rows[0][3] = offset[0];
    rows[1][3] = offset[1];
    rows[2][3] = offset[2];
    Transform3d::from_rows(rows)
}

/// The volume transform to fold for a single-volume object on the unsliced
/// route (bbs_3mf.cpp:2337-2358): present when composing the first instance
/// with the volume moves its offset, which is exactly the upstream
/// condition. The sliced route never folds.
pub(super) fn folded_volume_transform(
    object: &crate::ProjectObject,
    sliced_route: bool,
) -> Option<Transform3d> {
    if sliced_route {
        return None;
    }
    let [volume] = object.volumes() else {
        return None;
    };
    let volume_transform = volume.transform();
    let first = object.instances().first()?.transform();
    (transform_offset(first.then(volume_transform)) != transform_offset(first))
        .then_some(volume_transform)
}

/// One instance after the single-volume fold: linear part unchanged, offset
/// replaced by the composed offset (bbs_3mf.cpp:2348-2355).
pub(super) fn folded_instance_transform(
    transform: Transform3d,
    volume_transform: Transform3d,
) -> Transform3d {
    with_transform_offset(
        transform,
        transform_offset(transform.then(volume_transform)),
    )
}
