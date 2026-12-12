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
    route: (bool, bool),
) -> bool {
    let (full_bambu_cli_slice, sliced_route) = route;
    let (volumes, parts) = (object.volumes(), settings.parts.as_slice());
    if volumes.is_empty() || volumes.len() != parts.len() {
        return false;
    }
    // The sliced route keeps its single-part admission; multipart affine
    // instances are admitted on the unsliced route only.
    if sliced_route && volumes.len() != 1 {
        return false;
    }
    let supported_options = settings
        .options
        .iter()
        .all(|entry| entry.key == "extruder" && entry.value == "1")
        || (full_bambu_cli_slice
            && matches!(settings.options.as_slice(), [entry] if entry.key == "extruder")
            && object
                .region_overrides()
                .extruder
                .is_some_and(|selector| selector.0 > 0));
    // A nonzero volume offset can be folded into the build matrix by the importer
    // (bbs_3mf.cpp:2337–2358), but that fold is single-volume only. Keep the
    // exact-identity case out of this projection for one part; for several
    // parts the loaded volume transforms are translations over centered
    // meshes, so only their linear parts must vanish.
    let volume_identity = |volume: &crate::ProjectVolume| {
        if volumes.len() == 1 {
            volume.transform() == Transform3d::IDENTITY
                && volume.source_transform() == Transform3d::IDENTITY
        } else {
            volume.transform().without_translation() == Transform3d::IDENTITY
                && volume.source_transform().without_translation() == Transform3d::IDENTITY
        }
    };
    let options_admitted = |part: &PartSettings| {
        if volumes.len() == 1 || sliced_route {
            part.options.is_empty()
        } else {
            part.options.iter().all(|entry| entry.key == "extruder")
        }
    };
    settings
        .auto_drop
        .as_deref()
        .is_none_or(|value| value == "1")
        && settings.module.is_empty()
        && supported_options
        && volumes.iter().zip(parts).all(|(volume, part)| {
            volume_identity(volume)
                && safe_name(volume.name())
                && part.id == volume.id()
                && options_admitted(part)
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
