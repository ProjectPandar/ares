use super::support::{Runner, compare};

const CUBE: &[u8] = include_bytes!("../../../../tests/parity/cube10.stl");

#[test]
fn dot_stl_filename_uses_whole_name_extension_like_native() {
    let Some(runner) = Runner::from_env("s10-dot-stl") else {
        return;
    };
    for (route, args) in [
        ("info", vec!["--info"]),
        ("export3mf", vec!["--export-3mf", "out.3mf"]),
        (
            "exportstl",
            vec!["--outputdir", "out", "--arrange", "0", "--export-stl"],
        ),
    ] {
        let (native, _) = compare(&runner, route, (".stl", CUBE), &args, |_| {});
        assert_eq!(native.code, Some(0), "{route}");
    }
}
