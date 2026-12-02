use super::{FIXTURES, slice_pair};

fn commands(gcode: &str) -> impl Iterator<Item = &str> {
    gcode.lines().filter_map(|line| {
        let command = line.split(';').next().unwrap().trim();
        let is_selection = command
            .strip_prefix('T')
            .is_some_and(|tool| !tool.is_empty() && tool.bytes().all(|byte| byte.is_ascii_digit()));
        (is_selection || command.starts_with("SET_PRESSURE_ADVANCE ")).then_some(command)
    })
}

fn assert_parallel_startup(case: &str, startup: &[&str], span: bool) {
    let input = std::fs::read(format!("{FIXTURES}/{case}.3mf")).unwrap();
    let Some([(_, native), (_, ares)]) = slice_pair(case, &input, 0) else {
        return;
    };
    let native = native.unwrap();
    let ares = ares.unwrap();
    let (native_start, native_layers) = native.split_once(";LAYER_CHANGE").unwrap();
    let (ares_start, ares_layers) = ares.split_once(";LAYER_CHANGE").unwrap();
    assert_eq!(
        commands(native_start).collect::<Vec<_>>(),
        startup,
        "{case}"
    );
    let native_after = commands(native_layers).collect::<Vec<_>>();
    if span {
        assert!(native_after.contains(&"T1"));
        assert!(native_after.contains(&"T0"));
        assert!(native_after.contains(&startup[1]));
    } else {
        assert!(native_after.is_empty());
    }
    assert_eq!(commands(ares_start).collect::<Vec<_>>(), startup, "{case}");
    assert_eq!(
        commands(ares_layers).collect::<Vec<_>>(),
        native_after,
        "{case}"
    );
}

const IDEX_PA: [&str; 2] = [
    "SET_PRESSURE_ADVANCE ADVANCE=0.021 EXTRUDER=extruder",
    "SET_PRESSURE_ADVANCE ADVANCE=0.036 EXTRUDER=extruder1",
];

const IQEX_PA: [&str; 4] = [
    IDEX_PA[0],
    IDEX_PA[1],
    "SET_PRESSURE_ADVANCE ADVANCE=0.047 EXTRUDER=extruder2",
    "SET_PRESSURE_ADVANCE ADVANCE=0.058 EXTRUDER=extruder3",
];

#[test]
fn template_free_idex_primary_selects_its_tool_at_startup() {
    let case = "idex-primary-generated";
    let input = std::fs::read(format!("{FIXTURES}/{case}.3mf")).unwrap();
    let Some([(_, native), (_, ares)]) = slice_pair(case, &input, 0) else {
        return;
    };
    for gcode in [native.unwrap(), ares.unwrap()] {
        let (startup, layers) = gcode.split_once(";LAYER_CHANGE").unwrap();
        assert_eq!(
            commands(startup).collect::<Vec<_>>(),
            ["SET_PRESSURE_ADVANCE ADVANCE=0.021", "T0"]
        );
        assert_eq!(commands(layers).next(), None);
    }
}

#[test]
fn idex_copy_starts_with_per_head_pressure_advance_and_no_selection() {
    assert_parallel_startup("idex-copy-generated", &IDEX_PA, false);
}

#[test]
fn idex_mirror_starts_with_per_head_pressure_advance_and_no_selection() {
    assert_parallel_startup("idex-mirror-generated", &IDEX_PA, false);
}

#[test]
fn iqex_multicolor_copy_keeps_span_selections_after_startup() {
    assert_parallel_startup("primary-and-span", &IQEX_PA, true);
}

#[test]
fn iqex_multicolor_mirror_keeps_span_selections_after_startup() {
    assert_parallel_startup("iqex-mirror-primary-and-span", &IQEX_PA, true);
}
