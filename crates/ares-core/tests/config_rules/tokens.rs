use ares_core::{
    OptionDefinition, OptionMode, OptionValueKind, option_definition, option_metadata,
};

pub fn random_value(rng: &mut Rng, key: &str) -> Option<String> {
    let def = option_definition(key)?;
    let default = def.default_value;
    match def.kind {
        OptionValueKind::Float => {
            let values = ["0", "0.1", "0.5", "-2", "1", "100"];
            Some(values[(rng.next() % values.len() as u64) as usize].to_owned())
                .filter(|v| v != default || default == "0")
        }
        OptionValueKind::Percent => {
            let values = ["0", "50", "100", "150", "-10"];
            Some(values[(rng.next() % values.len() as u64) as usize].to_owned())
        }
        OptionValueKind::FloatOrPercent => {
            let values = ["0", "0%", "10", "50%", "200%"];
            Some(values[(rng.next() % values.len() as u64) as usize].to_owned())
        }
        OptionValueKind::Int => {
            let values = ["0", "1", "2", "-1", "5"];
            Some(values[(rng.next() % values.len() as u64) as usize].to_owned())
        }
        OptionValueKind::Bool => Some(if rng.next() & 1 == 0 { "0" } else { "1" }.to_owned()),
        OptionValueKind::Floats | OptionValueKind::FloatsNullable => {
            let values = ["0", "0.1,0.2", "-1", "100"];
            Some(values[(rng.next() % values.len() as u64) as usize].to_owned())
        }
        OptionValueKind::Percents | OptionValueKind::PercentsNullable => {
            let values = ["0", "50,50", "100", "-10"];
            Some(values[(rng.next() % values.len() as u64) as usize].to_owned())
        }
        OptionValueKind::FloatsOrPercents => {
            let values = ["0", "50%,100%", "0%"];
            Some(values[(rng.next() % values.len() as u64) as usize].to_owned())
        }
        OptionValueKind::Ints | OptionValueKind::IntsNullable => {
            let values = ["0", "0,1", "2", "-1"];
            Some(values[(rng.next() % values.len() as u64) as usize].to_owned())
        }
        OptionValueKind::Bools | OptionValueKind::BoolsNullable => {
            Some(if rng.next() & 1 == 0 { "0" } else { "1" }.to_owned())
        }
        OptionValueKind::Enum | OptionValueKind::Enums | OptionValueKind::EnumsNullable => {
            for (name, token) in [
                ("display_orientation", "landscape"),
                ("material_print_speed", "slow"),
                ("support_pillar_connection_mode", "zigzag"),
            ] {
                if key == name && default != token {
                    return Some(token.to_owned());
                }
            }
            let mut candidates: Vec<&str> = option_metadata(key)
                .map(|m| m.enum_values.to_vec())
                .unwrap_or_default();
            if let Some(keys) = def.enum_type_keys {
                candidates.extend_from_slice(keys);
            }
            candidates.sort_unstable();
            candidates.dedup();
            if candidates.is_empty() {
                return None;
            }
            let token = candidates[(rng.next() % candidates.len() as u64) as usize];
            if def.kind == OptionValueKind::Enum || def.kind == OptionValueKind::EnumsNullable {
                Some(token.to_owned())
            } else {
                Some(token.to_owned())
            }
        }
        OptionValueKind::String => Some(format!("rule{}", rng.next() % 7)),
        OptionValueKind::Strings => Some(format!("rule{},other", rng.next() % 7)),
        OptionValueKind::Point => Some("1x2".to_owned()),
        OptionValueKind::Points => Some("1x2,3x4".to_owned()),
        OptionValueKind::PointsGroups => Some("1x2,3x4".to_owned()),
    }
}

pub fn switched_value(def: &OptionDefinition) -> Option<String> {
    let key = def.key;
    let default = def.default_value;
    match def.kind {
        OptionValueKind::Float => Some(if default.trim() == "0" { "1" } else { "0" }.to_owned()),
        OptionValueKind::Percent => Some(if default.trim() == "0" { "50" } else { "0" }.to_owned()),
        OptionValueKind::FloatOrPercent => {
            Some(if default.trim() == "0" { "50%" } else { "0" }.to_owned())
        }
        OptionValueKind::Int => Some(if default.trim() == "0" { "1" } else { "0" }.to_owned()),
        OptionValueKind::Bool => Some(if default.trim() == "true" { "0" } else { "1" }.to_owned()),
        OptionValueKind::Floats | OptionValueKind::FloatsNullable => {
            Some(if default.trim() == "0" { "0.5" } else { "0" }.to_owned())
        }
        OptionValueKind::Percents | OptionValueKind::PercentsNullable => {
            Some(if default.trim() == "0" { "50" } else { "0" }.to_owned())
        }
        OptionValueKind::FloatsOrPercents => {
            Some(if default.trim() == "0" { "50%" } else { "0" }.to_owned())
        }
        OptionValueKind::Ints | OptionValueKind::IntsNullable => {
            Some(if default.trim() == "0" { "1" } else { "0" }.to_owned())
        }
        OptionValueKind::Bools | OptionValueKind::BoolsNullable => Some(
            if default.trim() == "true" || default.trim() == "1" {
                "0"
            } else {
                "1"
            }
            .to_owned(),
        ),
        OptionValueKind::Enum | OptionValueKind::Enums | OptionValueKind::EnumsNullable => {
            for (name, token) in [
                ("display_orientation", "landscape"),
                ("material_print_speed", "slow"),
                ("support_pillar_connection_mode", "zigzag"),
            ] {
                if key == name && default != token {
                    return Some(token.to_owned());
                }
            }
            let mut candidates: Vec<&str> = option_metadata(key)
                .map(|m| m.enum_values.to_vec())
                .unwrap_or_default();
            if let Some(keys) = def.enum_type_keys {
                candidates.extend_from_slice(keys);
            }
            candidates.sort_unstable();
            candidates.dedup();
            candidates
                .into_iter()
                .find(|c| *c != default)
                .map(str::to_owned)
        }
        OptionValueKind::String => Some("rule-switched".to_owned()),
        OptionValueKind::Strings => Some("rule-switched".to_owned()),
        OptionValueKind::Point => Some("1x2".to_owned()),
        OptionValueKind::Points => Some("1x2,3x4".to_owned()),
        OptionValueKind::PointsGroups => Some("1x2,3x4".to_owned()),
    }
}

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

pub fn mode_token(mode: OptionMode) -> &'static str {
    match mode {
        OptionMode::Simple => "simple",
        OptionMode::Advanced => "advanced",
        OptionMode::Expert => "expert",
        OptionMode::Develop => "develop",
    }
}
