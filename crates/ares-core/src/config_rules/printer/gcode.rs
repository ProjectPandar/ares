//! Machine G-code page (`Tab.cpp:6854-6859`).

use super::super::print_toggle::Toggle;

pub(super) fn run(t: &mut Toggle<'_>) {
    t.line(
        "wrapping_detection_gcode",
        t.facts.printer.support_wrapping_detection,
        -1,
        "The selected printer does not support wrapping detection.",
    );
}
