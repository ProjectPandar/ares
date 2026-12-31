use super::common::*;
use super::large::box_soup;

#[test]
fn clamp_below_bottom_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let soup = box_soup();
    let input = soup_bytes(&soup);
    let bottom = 0.05f32;
    let args = vec!["clamp".into(), bits(bottom)];
    let expected = run_probe(&probe, &args, &input);
    let mut actual = soup;
    clamp_below_bottom(&mut actual, bottom);
    assert_eq!(soup_bytes(&actual), expected, "clamp_below_bottom");
}

#[test]
fn snap_bottom_to_flat_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let soup = box_soup();
    let input = soup_bytes(&soup);
    for (bottom, tol) in [(0.05f32, 0.1f64), (0.0f32, 0.05f64), (0.05, 0.0)] {
        let args = vec!["snap".into(), bits(bottom), bits64(tol)];
        let expected = run_probe(&probe, &args, &input);
        let mut actual = soup.clone();
        let dirty = snap_bottom_to_flat(&mut actual, bottom, tol);
        let mut bytes = soup_bytes(&actual);
        push_u32(&mut bytes, dirty as u32);
        assert_eq!(
            bytes, expected,
            "snap_bottom_to_flat bottom={bottom} tol={tol}"
        );
    }
}
