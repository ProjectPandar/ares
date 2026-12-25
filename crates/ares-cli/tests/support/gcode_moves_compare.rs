use std::fmt::Write as _;

/// Per-field tolerance. Fixed by the M853 spec; never loosen — an upstream
/// mismatch beyond these bounds is escalated, not absorbed.
#[derive(Clone, Copy)]
pub(crate) enum Rule {
    /// Integer fields and values upstream copies verbatim from a G-code word
    /// or a single f32 product (`m_feedrate`, `m_fan_speed`,
    /// `m_extruder_temps`): bit-identical.
    Integer,
    /// Verbatim f32 values must have identical bits.
    Exact,
    /// One f32 rounding step: values upstream derives from f64 state narrowed
    /// to f32 (`Vec3f` position, `delta_extruder`, `m_travel_dist`) or from a
    /// short f32 formula (`width`/`height`/`mm3_per_mm`, `:3880-3945`).
    Ulp1,
    /// `time[Normal]` is `block.time()` (`:463`), an f32 trapezoid evaluation
    /// of planner state.
    Ulp2,
}

pub(crate) const RULES: [(&str, Rule); 19] = [
    ("gcode_id", Rule::Integer),
    ("type", Rule::Integer),
    ("role", Rule::Integer),
    ("extruder_id", Rule::Integer),
    ("cp_color_id", Rule::Integer),
    ("x", Rule::Ulp1),
    ("y", Rule::Ulp1),
    ("z", Rule::Ulp1),
    ("delta_extruder", Rule::Ulp1),
    ("feedrate", Rule::Exact),
    ("width", Rule::Ulp1),
    ("height", Rule::Ulp1),
    ("mm3_per_mm", Rule::Ulp1),
    ("travel_dist", Rule::Ulp1),
    ("fan_speed", Rule::Exact),
    ("temperature", Rule::Exact),
    ("time0", Rule::Ulp2),
    ("layer_id", Rule::Integer),
    ("internal_only", Rule::Integer),
];

pub(crate) struct Report {
    pub(crate) mismatches: usize,
    pub(crate) diff: String,
}

pub(crate) fn check(rule: &Rule, oracle: &str, ares: &str) -> (bool, String) {
    let bound = match rule {
        Rule::Integer => {
            return (
                oracle.parse::<u32>().unwrap() == ares.parse::<u32>().unwrap(),
                String::new(),
            );
        }
        Rule::Exact => return (oracle == ares || f32_eq(oracle, ares), String::new()),
        Rule::Ulp1 => 1,
        Rule::Ulp2 => 2,
    };
    let ulp = ulp_distance(oracle, ares);
    (ulp <= bound, ulp.to_string())
}

pub(crate) fn compare(expected: &[Vec<String>], actual: &[Vec<String>]) -> Report {
    let mut diff = String::from("move,field,oracle,ares,ulp\n");
    let mut mismatches = 0;
    for (index, (expected, actual)) in expected.iter().zip(actual).enumerate() {
        for (field, (name, rule)) in RULES.iter().enumerate() {
            let (oracle, ares) = (&expected[field], &actual[field]);
            let (within, ulp) = check(rule, oracle, ares);
            if !within {
                mismatches += 1;
                writeln!(diff, "{index},{name},{oracle},{ares},{ulp}").unwrap();
            }
        }
    }
    if expected.len() != actual.len() {
        mismatches += 1;
        writeln!(diff, "-,move_count,{},{},", expected.len(), actual.len()).unwrap();
    }
    Report { mismatches, diff }
}

pub(crate) fn parse(value: &str) -> f32 {
    value
        .parse()
        .unwrap_or_else(|_| panic!("not a float: {value}"))
}

pub(crate) fn f32_eq(left: &str, right: &str) -> bool {
    parse(left).to_bits() == parse(right).to_bits()
}

/// Distance in representable f32 values (`-0.0` and `+0.0` share ordinal 0).
pub(crate) fn ulp_distance(left: &str, right: &str) -> u64 {
    let ordered = |value: f32| {
        let bits = value.to_bits() as i32;
        i64::from(if bits < 0 { i32::MIN - bits } else { bits })
    };
    ordered(parse(left)).abs_diff(ordered(parse(right)))
}
