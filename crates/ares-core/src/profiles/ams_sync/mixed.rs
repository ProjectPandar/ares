use super::AmsSyncState;

pub(super) struct MixedSlots {
    slots: Vec<(String, String, String)>,
    strings: [Option<Vec<String>>; 4],
    flags: [Option<Vec<bool>>; 3],
}

impl MixedSlots {
    pub(super) fn strip(state: &mut AmsSyncState) -> Option<Self> {
        let slots = &mut state.slots;
        let positions: Vec<_> = state
            .filament_is_mixed
            .as_ref()?
            .iter()
            .zip(&slots.filaments)
            .enumerate()
            .filter_map(|(index, (mixed, _))| mixed.then_some(index))
            .collect();
        if positions.is_empty() {
            return None;
        }
        let snapshots = positions
            .iter()
            .map(|&index| {
                (
                    slots.filaments[index].clone(),
                    slots
                        .filament_colour
                        .get(index)
                        .cloned()
                        .unwrap_or_default(),
                    slots
                        .filament_colour_type
                        .get(index)
                        .cloned()
                        .unwrap_or_default(),
                )
            })
            .collect();
        // PresetBundle.cpp:4763-4767 resizes the prefix, even with non-trailing flags.
        let count = slots.filaments.len() - positions.len();
        slots.filaments.truncate(count);
        slots.filament_colour.resize(count, String::new());
        slots.filament_colour_type.resize(count, String::new());
        slots.filament_map.resize(count, 1);
        Some(Self {
            slots: snapshots,
            strings: strings(state).map(|values| capture(values, &positions, count)),
            flags: flags(state).map(|values| capture(values, &positions, count)),
        })
    }

    pub(super) fn append(self, state: &mut AmsSyncState, multi: &mut Vec<Vec<String>>) {
        let count = state.slots.filaments.len();
        restore(strings(state), self.strings, count);
        restore(flags(state), self.flags, count);
        let slots = &mut state.slots;
        for (preset, colour, colour_type) in self.slots {
            multi.push(vec![colour.clone()]);
            slots.filaments.push(preset);
            slots.filament_colour.push(colour);
            slots.filament_colour_type.push(colour_type);
            slots.filament_map.push(1);
        }
    }
}

fn strings(state: &mut AmsSyncState) -> [&mut Option<Vec<String>>; 4] {
    [
        &mut state.filament_mixed_components,
        &mut state.filament_mixed_sublayer_ratios,
        &mut state.filament_mixed_gradient_range,
        &mut state.filament_mixed_gradient_curve,
    ]
}

fn flags(state: &mut AmsSyncState) -> [&mut Option<Vec<bool>>; 3] {
    [
        &mut state.filament_is_mixed,
        &mut state.filament_mixed_gradient,
        &mut state.filament_mixed_gradient_per_part,
    ]
}

fn capture<T: Clone + Default>(
    values: &mut Option<Vec<T>>,
    indices: &[usize],
    count: usize,
) -> Option<Vec<T>> {
    let values = values.as_mut()?;
    let saved = indices
        .iter()
        .map(|&index| values.get(index).cloned().unwrap_or_default())
        .collect();
    values.resize(count, T::default());
    Some(saved)
}

fn restore<T: Clone + Default, const N: usize>(
    fields: [&mut Option<Vec<T>>; N],
    snapshots: [Option<Vec<T>>; N],
    count: usize,
) {
    for (values, saved) in fields.into_iter().zip(snapshots) {
        if let (Some(values), Some(saved)) = (values, saved) {
            values.resize(count, T::default());
            values.extend(saved);
        }
    }
}
