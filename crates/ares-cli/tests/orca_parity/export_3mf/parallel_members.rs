//! ZIP member groups that upstream writes from a parallel loop.

use std::ops::Range;

pub(crate) fn is_object_model(name: &str) -> bool {
    name.strip_prefix("3D/Objects/")
        .and_then(|file| file.strip_suffix(".model"))
        .is_some_and(|stem| !stem.is_empty() && !stem.contains('/'))
}

/// Native walks `Auxiliaries/` with a filesystem directory iterator
/// (`bbs_3mf.cpp:9136-9193`), so sibling order follows the file system listing.
pub(crate) fn is_auxiliary(name: &str) -> bool {
    name.starts_with("Auxiliaries/")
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

/// The same contiguous parallel-written span must occupy the same positions
/// (start and length) in both archives.
pub(crate) fn aligned_parallel_span<'a, 'b>(
    expected: impl Iterator<Item = &'a str>,
    actual: impl Iterator<Item = &'b str>,
    belongs: fn(&str) -> bool,
) -> (Range<usize>, Range<usize>) {
    let expected_span = parallel_span(expected, belongs);
    let actual_span = parallel_span(actual, belongs);
    assert_eq!(
        expected_span, actual_span,
        "parallel ZIP member span differs between archives"
    );
    (expected_span, actual_span)
}

pub(crate) fn sort_aligned_span<T>(
    expected: &mut [T],
    actual: &mut [T],
    belongs: fn(&str) -> bool,
    name: fn(&T) -> &str,
) {
    let (expected_span, actual_span) =
        aligned_parallel_span(expected.iter().map(name), actual.iter().map(name), belongs);
    expected[expected_span].sort_unstable_by(|left, right| name(left).cmp(name(right)));
    actual[actual_span].sort_unstable_by(|left, right| name(left).cmp(name(right)));
}
