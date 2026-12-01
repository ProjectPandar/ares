//! `Semver.hpp` and `deps_src/semver/semver.c`: Native version representation.

use std::cmp::Ordering;

#[derive(Debug, Default)]
pub(super) struct Version {
    numbers: [i32; 3],
    prerelease: Option<String>,
    metadata: Option<String>,
}

impl Version {
    pub fn parse(input: &str) -> Option<Self> {
        if input.len() > 255
            || !input
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'+'))
        {
            return None;
        }
        let (input, metadata) = input
            .split_once('+')
            .map_or((input, None), |(a, b)| (a, Some(b)));
        let (input, prerelease) = input
            .split_once('-')
            .map_or((input, None), |(a, b)| (a, Some(b)));
        let values = input
            .split('.')
            .map(|part| {
                if part.len() > 50 {
                    return None;
                }
                if part.is_empty() {
                    Some(0)
                } else {
                    part.parse::<i32>().ok()
                }
            })
            .collect::<Option<Vec<_>>>()?;
        let numbers = match values.as_slice() {
            [major, minor] => [*major, *minor, 0],
            [major, minor, patch] => [*major, *minor, *patch],
            [major, minor, patch, build] => {
                [*major, *minor, patch.checked_mul(100)?.checked_add(*build)?]
            }
            _ => return None,
        };
        Some(Self {
            numbers,
            prerelease: prerelease.map(str::to_owned),
            metadata: metadata.map(str::to_owned),
        })
    }

    pub fn native_text(&self) -> String {
        let [major, minor, patch] = self.numbers;
        let mut value = format!("{major}.{minor}.{}.{}", patch / 100, patch % 100);
        if let Some(prerelease) = &self.prerelease {
            value.push('-');
            value.push_str(prerelease);
        }
        if let Some(metadata) = &self.metadata {
            value.push('+');
            value.push_str(metadata);
        }
        value
    }

    pub fn compare(&self, other: &Self) -> Ordering {
        self.numbers.cmp(&other.numbers).then_with(|| {
            compare_prerelease(self.prerelease.as_deref(), other.prerelease.as_deref())
        })
    }
}

fn numeric_identifier(value: &str) -> Option<i32> {
    if value.is_empty() {
        Some(0)
    } else {
        value.parse().ok()
    }
}

fn compare_prerelease(left: Option<&str>, right: Option<&str>) -> Ordering {
    match (left, right) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(left), Some(right)) if left == right => Ordering::Equal,
        (Some("dev"), Some(_)) => Ordering::Greater,
        (Some(_), Some("dev")) => Ordering::Less,
        (Some(left), Some(right)) => {
            let mut a = left.split('.');
            let mut b = right.split('.');
            loop {
                let order = match (a.next(), b.next()) {
                    (None, None) => return Ordering::Equal,
                    (None, Some(_)) => return Ordering::Less,
                    (Some(_), None) => return Ordering::Greater,
                    (Some(a), Some(b)) => match (numeric_identifier(a), numeric_identifier(b)) {
                        (Some(a), Some(b)) => a.cmp(&b),
                        (Some(_), None) => Ordering::Less,
                        (None, Some(_)) => Ordering::Greater,
                        (None, None) => a.cmp(b),
                    },
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}
