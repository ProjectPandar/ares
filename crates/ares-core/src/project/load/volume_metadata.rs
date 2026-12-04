use crate::{
    SliceError,
    options::RegionOptionOverrides,
    project::{
        ProjectVolumeType, Transform3d,
        model_settings::{MeshStatistics, Metadata, PartSettings},
    },
};

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct SelectedVolumeMetadata {
    pub(crate) id: u32,
    pub(crate) name: String,
    pub(crate) volume_type: ProjectVolumeType,
    pub(crate) region_overrides: RegionOptionOverrides,
    pub(crate) source_transform: Transform3d,
    pub(crate) mesh_shared_id: Option<i32>,

    pub(crate) mesh_statistics: MeshStatistics,
}

pub(super) fn select(
    parts: &[PartSettings],
    leaf_index: usize,
    leaf_id: u32,
) -> Result<SelectedVolumeMetadata, SliceError> {
    let selected = parts
        .get(leaf_index)
        .filter(|part| part.id == leaf_id)
        .or_else(|| parts.iter().find(|part| part.id == leaf_id));
    selected.map_or_else(
        || {
            Ok(SelectedVolumeMetadata {
                id: leaf_id,
                name: String::new(),
                volume_type: ProjectVolumeType::ModelPart,
                region_overrides: RegionOptionOverrides::default(),
                source_transform: Transform3d::IDENTITY,
                mesh_shared_id: None,

                mesh_statistics: MeshStatistics::default(),
            })
        },
        from_part,
    )
}

pub(super) fn validate(part: &PartSettings) -> Result<(), SliceError> {
    from_part(part).map(|_| ())
}

fn from_part(part: &PartSettings) -> Result<SelectedVolumeMetadata, SliceError> {
    let mut name = String::new();
    let mut volume_type = parse_volume_type("subtype", &part.subtype)?;
    let (source_transform, mesh_shared_id) = matrix_and_sharing_key(&part.retained_metadata)?;

    for entry in &part.retained_metadata {
        match entry.key.as_str() {
            "name" => name.clone_from(&entry.value),
            "volume_type" | "part_type" => {
                volume_type = parse_volume_type(&entry.key, &entry.value)?;
            }
            "source_file" | "source_object_id" | "source_volume_id" | "source_offset_x"
            | "source_offset_y" | "source_offset_z" | "source_in_inches" | "source_in_meters"
            | "matrix" | "mesh_shared" => {}
            _ => unreachable!("part structural metadata was classified before assembly"),
        }
    }

    Ok(SelectedVolumeMetadata {
        id: part.id,
        name,
        volume_type,
        region_overrides: part.region_overrides.clone(),
        source_transform,
        mesh_shared_id,

        mesh_statistics: part.mesh_stat.clone().unwrap_or_default(),
    })
}

// bbs_3mf.cpp:5245–5267 shares two matches between the matrix and mesh sharing key.
fn matrix_and_sharing_key(entries: &[Metadata]) -> Result<(Transform3d, Option<i32>), SliceError> {
    let mut matrix = Transform3d::IDENTITY;
    let mut key = None;
    let matches = entries
        .iter()
        .filter(|entry| matches!(entry.key.as_str(), "matrix" | "mesh_shared"));
    for entry in matches.take(2) {
        if entry.key == "matrix" {
            let transform = Transform3d::parse_row_major(&entry.value)
                .map_err(|_| invalid("matrix is not a valid row-major transform"))?;
            matrix = if is_approx_identity(transform) {
                Transform3d::IDENTITY
            } else {
                transform
            };
        } else {
            key = Some(atoi(&entry.value));
        }
    }
    Ok((matrix, key))
}

fn is_approx_identity(matrix: Transform3d) -> bool {
    let (norm, distance) = matrix
        .as_matrix()
        .iter()
        .flatten()
        .zip(Transform3d::IDENTITY.as_matrix().iter().flatten())
        .fold((0.0, 0.0), |(norm, distance), (value, identity)| {
            let delta = value - identity;
            (norm + value * value, distance + delta * delta)
        });
    // Eigen 5.0.1 Core/Fuzzy.h:20–27 compares squared Frobenius norms.
    const PRECISION: f64 = 1e-10;
    distance <= PRECISION * PRECISION * norm.min(4.0)
}

fn atoi(value: &str) -> i32 {
    let bytes = value.as_bytes();
    let mut cursor = 0;
    while cursor < bytes.len() && matches!(bytes[cursor], b' ' | b'\t' | b'\n' | b'\r' | 11 | 12) {
        cursor += 1;
    }
    let negative = bytes.get(cursor) == Some(&b'-');
    if matches!(bytes.get(cursor), Some(b'+' | b'-')) {
        cursor += 1;
    }
    let mut number = 0_i32;
    for &digit in &bytes[cursor..] {
        if !digit.is_ascii_digit() {
            break;
        }
        number = number
            .wrapping_mul(10)
            .wrapping_add(i32::from(digit - b'0'));
    }
    if negative {
        number.wrapping_neg()
    } else {
        number
    }
}

fn parse_volume_type(key: &str, value: &str) -> Result<ProjectVolumeType, SliceError> {
    match value {
        "normal_part" => Ok(ProjectVolumeType::ModelPart),
        "negative_part" => Ok(ProjectVolumeType::NegativeVolume),
        "modifier_part" => Ok(ProjectVolumeType::ParameterModifier),
        "support_enforcer" => Ok(ProjectVolumeType::SupportEnforcer),
        "support_blocker" => Ok(ProjectVolumeType::SupportBlocker),
        _ => Err(invalid(format!(
            "{key} \"{}\" is not a fixed volume type",
            bounded(value)
        ))),
    }
}

fn bounded(value: &str) -> String {
    let mut escaped = value.escape_debug();
    let output = escaped.by_ref().take(96).collect::<String>();
    if escaped.next().is_some() {
        let mut output = output;
        output.push_str("...");
        output
    } else {
        output
    }
}

fn invalid(reason: impl std::fmt::Display) -> SliceError {
    SliceError::InvalidInput(format!("invalid project volume metadata: {reason}"))
}
