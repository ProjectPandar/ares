use super::{FIXTURES, slice_pair};

fn assert_refused(case: &str, reason: &str) {
    let input = std::fs::read(format!("{FIXTURES}/{case}.3mf")).unwrap();
    let Some([(native, native_gcode), (ares, ares_gcode)]) = slice_pair(case, &input, 205) else {
        return;
    };
    assert_eq!(
        String::from_utf8(native.stderr.clone()).unwrap().trim_end(),
        reason
    );
    assert_eq!(ares.stderr, native.stderr);
    assert!(native_gcode.is_none());
    assert!(ares_gcode.is_none());
}

#[test]
fn parallel_mode_rejects_two_colours_on_one_gantry() {
    assert_refused(
        "single-gantry-colours",
        "Multi-color in this mode isn't a parallel-print scenario — all of the active tools sit on a single gantry, so there's no second gantry being copied or mirrored to. Switch the plate to Primary mode for multi-color printing on a single gantry, or define an IDEX/IQEX mode that includes tools on a second gantry.",
    );
}

#[test]
fn parallel_mode_rejects_two_colours_without_a_span_partner() {
    assert_refused(
        "missing-span",
        "Multi-color prints in IDEX/IQEX parallel modes require a Span tool on the primary's gantry — without one, the mode doesn't declare a within-gantry multicolor partner. Either reduce the print to a single filament, switch to Primary mode, or open the printer settings IDEX/IQEX Modes editor and mark a tool on the primary's gantry as Span.",
    );
}

#[test]
fn parallel_mode_rejects_a_model_using_only_a_replay_head() {
    assert_refused(
        "replay-head-only",
        "IDEX/IQEX mode \"copy\" prints with T0, but this plate's filaments are on T1. Assign a filament loaded on T0, or switch this plate to Primary mode.",
    );
}

#[test]
fn span_mode_rejects_a_colour_on_an_iqex_replay_head() {
    assert_refused(
        "replay-head-colour",
        "In this Span mode, colors are printed only by T0/T1, but filament 3 is routed to T2. Use filaments routed to T0/T1, or switch this plate to Primary mode.",
    );
}

#[test]
fn iqex_copy_accepts_two_colours_on_primary_and_span() {
    let input = std::fs::read(format!("{FIXTURES}/primary-and-span.3mf")).unwrap();
    let Some([(_, native), (_, ares)]) = slice_pair("primary-and-span", &input, 0) else {
        return;
    };
    for gcode in [native.unwrap(), ares.unwrap()] {
        assert!(
            gcode
                .lines()
                .any(|line| line == "SET_PRINT_MODE MODE=MULTICOLOR_COPY01")
        );
        assert!(gcode.lines().any(|line| line == "T0"));
        assert!(gcode.lines().any(|line| line == "T1"));
    }
}
