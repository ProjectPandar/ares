use super::{FIXTURES, slice_pair};

type Extrusion = ([i64; 2], f64);

fn extrusions(gcode: &str) -> Vec<Extrusion> {
    let (_, layers) = gcode.split_once(";LAYER_CHANGE").unwrap();
    let mut position = [None; 2];
    let mut moves = Vec::new();
    for line in layers.lines() {
        let mut words = line.split(';').next().unwrap().split_ascii_whitespace();
        if !matches!(words.next(), Some("G0" | "G1" | "G2" | "G3")) {
            continue;
        }
        let mut has_xy = false;
        let mut extrusion = None;
        for word in words {
            if let Some(value) = word.strip_prefix('E') {
                extrusion = Some(value.parse::<f64>().unwrap());
            } else if let Some((axis, value)) = word
                .strip_prefix('X')
                .map(|value| (0, value))
                .or_else(|| word.strip_prefix('Y').map(|value| (1, value)))
            {
                position[axis] = Some((value.parse::<f64>().unwrap() * 1000.0).round() as i64);
                has_xy = true;
            }
        }
        if has_xy && let Some(amount) = extrusion.filter(|&amount| amount > 0.0) {
            moves.push((position.map(Option::unwrap), amount));
        }
    }
    moves
}

fn definitions(gcode: &str) -> Vec<&str> {
    gcode
        .lines()
        .filter(|line| line.starts_with("EXCLUDE_OBJECT_DEFINE "))
        .collect()
}

fn pair(case: &str) -> Option<[String; 2]> {
    let input = std::fs::read(format!("{FIXTURES}/{case}.3mf")).unwrap();
    slice_pair(case, &input, 0).map(|pair| pair.map(|(_, gcode)| gcode.unwrap()))
}

fn assert_firmware_frame(mode: &str) {
    let Some([native_off, ares_off]) = pair(&format!("idex-{mode}-generated")) else {
        return;
    };
    let [native_on, ares_on] = pair(&format!("idex-{mode}-firmware")).unwrap();
    let native_moves = [extrusions(&native_off), extrusions(&native_on)];
    let [off, on] = &native_moves;
    assert!(!off.is_empty());
    assert_eq!(off.len(), on.len());
    for (&([x, y], amount), &shifted) in off.iter().zip(on) {
        assert_eq!(shifted, ([x - 110_000, y - 200_000], amount));
    }
    for (gcode, expected) in [ares_off.as_str(), ares_on.as_str()]
        .into_iter()
        .zip(native_moves)
    {
        let actual = extrusions(gcode);
        assert_eq!(actual.len(), expected.len());
        for (index, (actual, expected)) in actual.into_iter().zip(expected).enumerate() {
            assert_eq!(actual, expected, "{mode} extrusion {index}");
        }
    }
    let unshifted = "EXCLUDE_OBJECT_DEFINE NAME=cube10.stl_id_0_copy_0 CENTER=155,285 POLYGON=[[150,280],[160,280],[160,290],[150,290],[150,280]]";
    let shifted = "EXCLUDE_OBJECT_DEFINE NAME=cube10.stl_id_0_copy_0 CENTER=45,85 POLYGON=[[40,80],[50,80],[50,90],[40,90],[40,80]]";
    assert_eq!(definitions(&native_off), [unshifted]);
    assert_eq!(definitions(&native_on), [shifted]);
    assert_eq!(definitions(&ares_off), [unshifted]);
    assert_eq!(definitions(&ares_on), [shifted]);
}

#[test]
fn idex_copy_uses_the_firmware_frame_for_moves_and_object_definitions() {
    assert_firmware_frame("copy");
}

#[test]
fn idex_mirror_uses_the_firmware_frame_for_moves_and_object_definitions() {
    assert_firmware_frame("mirror");
}
