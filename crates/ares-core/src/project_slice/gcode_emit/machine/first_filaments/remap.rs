use crate::OrcaInts;
use crate::project_slice::gcode_emit::value;

fn int_at(values: &OrcaInts, index: usize) -> i32 {
    values
        .0
        .get(index)
        .or_else(|| values.0.first())
        .map_or(0, |value| value.0)
}

pub(super) fn apply_physical_map(filaments: Vec<i32>, physical_map: &OrcaInts) -> Vec<i32> {
    let mut remapped = vec![-1; filaments.len()];
    for (index, filament) in filaments.into_iter().enumerate() {
        let target = int_at(physical_map, index);
        if let Ok(target) = usize::try_from(target)
            && target < remapped.len()
        {
            remapped[target] = filament;
        }
    }
    remapped
}

pub(super) fn as_value(filaments: &[i32]) -> value::Value {
    value::Value::List(
        filaments
            .iter()
            .map(|&filament| value::Value::Integer(i64::from(filament)))
            .collect(),
    )
}
