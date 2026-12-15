//! ZIP member groups that upstream writes from a parallel loop.

use std::ops::Range;

pub(crate) fn is_object_model(name: &str) -> bool {
    name.strip_prefix("3D/Objects/")
        .and_then(|file| file.strip_suffix(".model"))
        .is_some_and(|stem| !stem.is_empty() && !stem.contains('/'))
}

/// The positions of one parallel-written member group, which must be contiguous.
pub(crate) fn parallel_span<'a>(
    mut names: impl Iterator<Item = &'a str>,
    belongs: fn(&str) -> bool,
) -> Range<usize> {
    let Some(start) = names.position(belongs) else {
        return 0..0;
    };
    let len = 1 + names.by_ref().take_while(|name| belongs(name)).count();
    assert!(
        names.all(|name| !belongs(name)),
        "split ZIP member span at index {start}"
    );
    start..start + len
}
