use std::collections::BTreeMap;

use super::{AmsTray, AmsTrayMapping, AmsTrayNotice, AmsTrayRef, presets::Presets};

const UNKNOWN_COLOUR: &str = "#CECECE";

#[derive(Clone, Default)]
pub(super) struct Slot {
    pub(super) preset: String,
    pub(super) colour: String,
    pub(super) colour_type: String,
    pub(super) multi_colour: Vec<String>,
}

impl Slot {
    pub(super) fn grey(preset: &str) -> Self {
        Self {
            preset: preset.to_owned(),
            colour: UNKNOWN_COLOUR.to_owned(),
            colour_type: "1".to_owned(),
            multi_colour: vec![UNKNOWN_COLOUR.to_owned()],
        }
    }

    fn for_tray(tray: &AmsTray, preset: &str) -> Self {
        Self {
            preset: preset.to_owned(),
            colour: tray.filament_colour.clone(),
            colour_type: tray.filament_colour_type.clone(),
            multi_colour: tray.filament_multi_colour.clone(),
        }
    }
}

pub(super) struct Prepared<'a> {
    // Raw indexes refer into the ordered map even after a tray has dropped out of the payload.
    pub(super) raw: Vec<&'a AmsTray>,
    pub(super) slots: Vec<Slot>,
    pub(super) notices: Vec<AmsTrayNotice>,
}

impl<'a> Prepared<'a> {
    pub(super) fn new(
        trays: &'a BTreeMap<i32, AmsTray>,
        previous: &[String],
        mut mapping: Option<&mut AmsTrayMapping>,
        presets: &Presets<'_>,
    ) -> Self {
        let mut slots = Vec::new();
        let mut notices = Vec::new();
        for (&tray_key, tray) in trays {
            if !tray.loaded() {
                slots.extend(empty_tray(tray, mapping.as_deref_mut()));
                continue;
            }
            let previous = previous.get(slots.len()).map(String::as_str);
            if let Some((name, notice)) = presets.match_tray(tray, previous) {
                slots.push(Slot::for_tray(tray, name));
                notices.extend(notice.map(|code| AmsTrayNotice { tray_key, code }));
            }
        }
        Self {
            raw: trays.values().collect(),
            slots,
            notices,
        }
    }

    pub(super) fn raw_index(&self, reference: &AmsTrayRef) -> Option<usize> {
        self.raw.iter().position(|tray| reference.matches(tray))
    }
}

fn empty_tray(tray: &AmsTray, mapping: Option<&mut AmsTrayMapping>) -> Option<Slot> {
    let Some(mapping) = mapping else {
        return tray.filament_slot_placeholder.then(Slot::default);
    };
    // PresetBundle.cpp:4607-4611 uses map size as the index range and inserts holes.
    for index in (0..mapping.len() as i32).rev() {
        if mapping.entry(index).or_default().matches(tray) {
            mapping.remove(&index);
        }
    }
    let mut slot = Slot::grey("Generic PLA");
    if !tray.filament_multi_colour.is_empty() {
        slot.multi_colour.clone_from(&tray.filament_multi_colour);
    }
    Some(slot)
}
