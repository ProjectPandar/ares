use crate::{
    SliceError,
    options::{
        model_config_deserialize::wire::{self, WireValue},
        registry::OptionValueKind,
    },
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

/// `OrcaSlicer.cpp:1854-1888`: an `inherits_group` shorter than two entries
/// is ignored; otherwise slot 0 is the process, the middle entries are the
/// filaments and the last entry is the printer. Empty slots fall back to the
/// project's current name.
#[derive(Clone, Debug, Default)]
pub(crate) struct SystemNames {
    group: Vec<String>,
}

impl SystemNames {
    pub(crate) fn from_raw(raw: &ProjectSettingsRaw) -> Result<Self, SliceError> {
        let mut group = match raw.get("inherits_group") {
            None => Vec::new(),
            Some(RawConfigValue::List(values)) => values
                .iter()
                .map(|value| match value {
                    RawConfigValue::Text(name) => {
                        match wire::decode(OptionValueKind::String, name)
                            .map_err(|error| SliceError::InvalidInput(error.to_string()))?
                        {
                            WireValue::Scalar(name) => Ok(name),
                            WireValue::Sequence(_) => {
                                unreachable!("String decoder returns a scalar")
                            }
                        }
                    }
                    _ => Err(SliceError::InvalidInput(
                        "inherits_group must contain strings".to_owned(),
                    )),
                })
                .collect::<Result<Vec<_>, _>>()?,
            Some(RawConfigValue::Text(token)) => {
                match wire::decode(OptionValueKind::Strings, token)
                    .map_err(|error| SliceError::InvalidInput(error.to_string()))?
                {
                    WireValue::Sequence(values) => values,
                    WireValue::Scalar(_) => unreachable!("Strings decoder returns a sequence"),
                }
            }
            Some(_) => {
                return Err(SliceError::InvalidInput(
                    "inherits_group must be a string vector".to_owned(),
                ));
            }
        };
        if group.len() < 2 {
            group.clear();
        }
        Ok(Self { group })
    }

    pub(crate) fn process<'a>(&'a self, current: &'a str) -> &'a str {
        self.group
            .first()
            .filter(|value| !value.is_empty())
            .map_or(current, String::as_str)
    }

    pub(crate) fn filament<'a>(&'a self, index: usize, current: &'a str) -> &'a str {
        let slot = index + 1;
        if slot + 1 >= self.group.len() || self.group[slot].is_empty() {
            return current;
        }
        self.group[slot].as_str()
    }

    pub(crate) fn printer<'a>(&'a self, current: &'a str) -> &'a str {
        self.group
            .last()
            .filter(|value| !value.is_empty())
            .map_or(current, String::as_str)
    }

    pub(crate) fn printer_system(&self) -> &str {
        self.group.last().map_or("", String::as_str)
    }

    pub(crate) fn slot(&self, slot: usize) -> &str {
        self.group.get(slot).map_or("", String::as_str)
    }

    pub(crate) fn group(&self) -> &[String] {
        &self.group
    }
}

/// `OrcaSlicer.cpp:1899-1909,2563-2593`: the three dimensions used by the
/// retained-machine admission, with the same bounding-box and integer truncation.
pub(crate) fn printable_size(raw: &ProjectSettingsRaw) -> [i32; 3] {
    let points = raw
        .get("printable_area")
        .map(point_pairs)
        .unwrap_or_default();
    let (width, depth) = if points.len() >= 4 {
        let (min_x, max_x, min_y, max_y) = points.iter().skip(1).fold(
            (points[0].0, points[0].0, points[0].1, points[0].1),
            |(min_x, max_x, min_y, max_y), &(x, y)| {
                (min_x.min(x), max_x.max(x), min_y.min(y), max_y.max(y))
            },
        );
        ((max_x - min_x) as i32, (max_y - min_y) as i32)
    } else {
        (0, 0)
    };
    let height = raw
        .get("printable_height")
        .and_then(|value| value.token())
        .and_then(|value| value.trim().parse::<f64>().ok())
        .map_or(0, |value| value as i32);
    [width, depth, height]
}

fn point_pairs(value: &RawConfigValue) -> Vec<(f64, f64)> {
    let tokens: Vec<String> = match value {
        RawConfigValue::List(values) => values.iter().filter_map(|value| value.token()).collect(),
        RawConfigValue::Text(value) => value.split(';').map(str::to_owned).collect(),
        _ => Vec::new(),
    };
    tokens
        .iter()
        .filter_map(|token| {
            let (x, y) = token.trim().split_once('x')?;
            Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
        })
        .collect()
}
