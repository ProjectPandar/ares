//! `Metadata/brim_ear_points.txt` import (`bbs_3mf.cpp:217`), the
//! per-object painted brim ear point carrier consumed by
//! `Brim.cpp:354-412 make_brim_ears`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::SliceError;
use crate::project::domain::Point3d;

use super::{PackagePath, ProjectArchive, domain::ProjectObject, numeric::atof, numeric::atoi};

const BRIM_EAR_POINTS_PATH: &str = "Metadata/brim_ear_points.txt";

/// `BrimPoint` (`Model.hpp`): model-space position plus the painted ear
/// radius (`head_front_radius`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrimPoint {
    pub position: [f32; 3],
    pub head_front_radius: f32,
}

/// `bbs_3mf.cpp:8053-8087` writes `%f` quadruples by one-based ordinal.
pub(super) fn write(objects: &[ProjectObject]) -> Option<(String, Vec<u8>)> {
    let mut text = String::from("brim_points_format_version=0\n");
    for (index, object) in objects.iter().enumerate() {
        if object.brim_points.is_empty() {
            continue;
        }
        write!(text, "object_id={}|", index + 1).unwrap();
        for (count, point) in object.brim_points.iter().enumerate() {
            if count > 0 {
                text.push(' ');
            }
            write!(
                text,
                "{:.6} {:.6} {:.6} {:.6}",
                point.position[0], point.position[1], point.position[2], point.head_front_radius
            )
            .unwrap();
        }
        text.push('\n');
    }
    if text == "brim_points_format_version=0\n" {
        return None;
    }
    Some((BRIM_EAR_POINTS_PATH.to_owned(), text.into_bytes()))
}

pub(super) fn load(
    archive: &mut ProjectArchive<'_>,
    paths: &BTreeSet<PackagePath>,
    objects: &mut [ProjectObject],
) -> Result<(), SliceError> {
    let mut matching = paths
        .iter()
        .filter(|path| path.as_str().eq_ignore_ascii_case(BRIM_EAR_POINTS_PATH))
        .collect::<Vec<_>>();
    matching.sort_by_key(|path| archive.entry_index(path));
    let mut points = BTreeMap::new();
    for path in matching {
        let bytes = archive.read(path)?;
        import_text(&String::from_utf8_lossy(&bytes), &mut points)?;
    }
    // bbs_3mf.cpp:2097-2100: one-based ModelObject ordinal, before plate
    // selection.
    for (index, object) in objects.iter_mut().enumerate() {
        if let Some(value) = points.remove(&((index + 1) as i32)) {
            object.set_brim_points(value);
        }
    }
    Ok(())
}

fn import_text(text: &str, points: &mut BTreeMap<i32, Vec<BrimPoint>>) -> Result<(), SliceError> {
    let text = text.strip_suffix('\n').unwrap_or(text);
    let mut records = text.split('\n');
    // bbs_3mf.cpp:3129-3134: optional version header parsed via std::stoi;
    // non-numeric or out-of-range version values fail 3MF import.
    let mut version = 0;
    if let Some(header) = records.next() {
        if let Some(value) = header.strip_prefix("brim_points_format_version=") {
            version = parse_stoi(value)?;
        } else {
            import_record(header, version, points);
        }
    }
    for record in records {
        import_record(record, version, points);
    }
    Ok(())
}

/// C++ `std::stoi` prefix integer parser (`bbs_3mf.cpp:3132`): skips leading
/// ASCII whitespace, parses optional sign and contiguous decimal digits, and
/// rejects missing digits or `i32` overflow.
fn parse_stoi(value: &str) -> Result<i32, SliceError> {
    let trimmed = value.trim_start_matches(|ch: char| ch.is_ascii_whitespace());
    let (sign_len, rest) = if let Some(rest) = trimmed.strip_prefix(['+', '-']) {
        (1, rest)
    } else {
        (0, trimmed)
    };
    let digit_len = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digit_len == 0 {
        return Err(SliceError::InvalidInput(
            "invalid brim_points_format_version".to_owned(),
        ));
    }
    trimmed[..sign_len + digit_len]
        .parse::<i32>()
        .map_err(|_| SliceError::InvalidInput("brim_points_format_version out of range".to_owned()))
}

fn import_record(record: &str, version: i32, points: &mut BTreeMap<i32, Vec<BrimPoint>>) {
    // bbs_3mf.cpp:3148-3158: malformed records (anything other than two `|`
    // fields and two `=` id fields) are nonfatal and skipped.
    let mut parts = record.split('|');
    let (Some(header), Some(values), None) = (parts.next(), parts.next(), parts.next()) else {
        return;
    };
    let mut id_parts = header.split('=');
    let (Some(_), Some(ordinal), None) = (id_parts.next(), id_parts.next(), id_parts.next()) else {
        return;
    };
    let ordinal = atoi(ordinal);
    if ordinal == 0 || points.contains_key(&ordinal) {
        return;
    }
    if version != 0 {
        points.insert(ordinal, Vec::new());
        return;
    }
    // bbs_3mf.cpp:3003-3007: four-value tuples through atof; short tails
    // read as no-conversion zeros.
    let tokens = values
        .split(' ')
        .filter(|token| !token.is_empty())
        .map(atof)
        .collect::<Vec<_>>();
    let tuples = tokens.chunks(4).map(|chunk| BrimPoint {
        position: [
            chunk.first().copied().unwrap_or(0.0) as f32,
            chunk.get(1).copied().unwrap_or(0.0) as f32,
            chunk.get(2).copied().unwrap_or(0.0) as f32,
        ],
        head_front_radius: chunk.get(3).copied().unwrap_or(0.0) as f32,
    });
    points.insert(ordinal, tuples.collect());
}

impl ProjectObject {
    pub fn brim_points(&self) -> &[BrimPoint] {
        &self.brim_points
    }

    pub(crate) fn set_brim_points(&mut self, points: Vec<BrimPoint>) {
        self.brim_points = points;
    }

    /// `Print.hpp:419-423`: the painted arm of `has_brim()` tests the raw
    /// loaded point list, not the filtered ear centers.
    pub(crate) fn has_brim_points(&self) -> bool {
        !self.brim_points.is_empty()
    }

    /// `Brim.cpp:411-428`: map the full model-space point through the first
    /// instance's linear transform pretranslated by `-PrintObject::center_offset()`
    /// into the first layer's mesh-centered space. The world-space `z > 0`
    /// filter evaluates through the full instance transform.
    pub(crate) fn brim_ear_centers(&self, center_offset: [f64; 2]) -> Vec<([f32; 2], f32)> {
        let instance = &self.instances()[0];
        let mut linear = instance.transform();
        linear.clear_translation_xy();
        let model_trsf =
            linear.pretranslated(Point3d::new(-center_offset[0], -center_offset[1], 0.0));
        self.brim_points
            .iter()
            .filter(|point| {
                let world = instance.transform().transform_point_f32(Point3d::new(
                    f64::from(point.position[0]),
                    f64::from(point.position[1]),
                    f64::from(point.position[2]),
                ));
                world[2] <= 0.0
            })
            .map(|point| {
                let center = model_trsf.transform_point_f32(Point3d::new(
                    f64::from(point.position[0]),
                    f64::from(point.position[1]),
                    f64::from(point.position[2]),
                ));
                ([center[0], center[1]], point.head_front_radius)
            })
            .collect()
    }
}

impl crate::Project {
    pub(crate) fn object_brim_points(&self, object: usize) -> &[BrimPoint] {
        &self.objects()[object].brim_points
    }

    pub(crate) fn set_object_brim_points(&mut self, object: usize, points: Vec<BrimPoint>) {
        self.objects_mut()[object].brim_points = points;
    }
}
