use std::cell::Cell;

thread_local! {
    static SLICE_STARTED: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn reset() {
    SLICE_STARTED.with(|flag| flag.set(false));
}

pub(crate) fn mark_started() {
    SLICE_STARTED.with(|flag| flag.set(true));
}

pub(crate) fn started() -> bool {
    SLICE_STARTED.with(Cell::get)
}

pub(crate) fn is_pre_loop_failure(failure: &crate::failure::CliFailure) -> bool {
    match failure.return_code() {
        Some(-21 | -2) => true,
        _ => !started(),
    }
}
