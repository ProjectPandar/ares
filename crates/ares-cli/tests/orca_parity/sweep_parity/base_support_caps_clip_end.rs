use super::{compare_slice, temp_root};

use std::{ffi::OsString, fmt::Write as _, fs, path::Path};

use serde_json::json;

use crate::{load_settings_cli::preset_files, runner::OrcaRunner};

fn append_box(obj: &mut String, base: usize, x: (f64, f64), y: (f64, f64), z: (f64, f64)) -> usize {
    let verts = [
        (x.0, y.0, z.0),
        (x.1, y.0, z.0),
        (x.1, y.1, z.0),
        (x.0, y.1, z.0),
        (x.0, y.0, z.1),
        (x.1, y.0, z.1),
        (x.1, y.1, z.1),
        (x.0, y.1, z.1),
    ];
    for (vx, vy, vz) in verts {
        writeln!(obj, "v {vx:.8} {vy:.8} {vz:.8}").unwrap();
    }
    let tris = [
        (1, 3, 2),
        (1, 4, 3),
        (5, 6, 7),
        (5, 7, 8),
        (1, 2, 6),
        (1, 6, 5),
        (2, 3, 7),
        (2, 7, 6),
        (3, 4, 8),
        (3, 8, 7),
        (4, 1, 5),
        (4, 5, 8),
    ];
    for (a, b, c) in tris {
        writeln!(obj, "f {} {} {}", a + base, b + base, c + base).unwrap();
    }
    base + 8
}

fn write_overhang_cap_obj(path: &Path) {
    // Inverted-L overhang with anchor pads symmetric around Y = 0 so the snug
    // support interface emits a long cap via `emit_very_long_arches` whose
    // horizontal `clip_start` edge lies on `y_rot = 15583501` (exact `.500`
    // G-code rounding boundary: 1 nm truncation flips `Y110.416` to `Y110.417`).
    let yt = 15.394972;
    let x_foot = 4.310186;
    let mut obj = String::new();
    let mut base = 0;
    base = append_box(&mut obj, base, (2.34, 3.71), (-yt - 2.88, -yt), (1.6, 2.2));
    base = append_box(
        &mut obj,
        base,
        (3.50, x_foot),
        (-yt - 0.65, -yt),
        (1.6, 2.2),
    );
    base = append_box(
        &mut obj,
        base,
        (2.34, 3.71),
        (-yt - 4.88, -yt - 2.88),
        (0.0, 2.2),
    );
    base = append_box(&mut obj, base, (-10.0, -8.5), (20.5, 22.0), (0.0, 0.6));
    append_box(&mut obj, base, (8.5, 10.0), (-22.0, -20.5), (0.0, 0.6));
    fs::write(path, obj).unwrap();
}

#[test]
fn base_support_caps_clip_end_horizontal_arch_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("base-support-caps-clip-end-");
    let presets = preset_files(&root, "BBL", "Bambu Lab X1 Carbon 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["enable_support"] = json!("1");
    process["support_type"] = json!("normal(auto)");
    process["support_style"] = json!("snug");
    process["enable_arc_fitting"] = json!("0");
    process["support_interface_top_layers"] = json!("2");
    process["support_interface_spacing"] = json!("0.5");
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let model = root.join("overhang_cap.obj");
    write_overhang_cap_obj(&model);
    let settings = format!("{};{}", presets[0], process_path.display());
    let argv: Vec<OsString> = vec![
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        presets[2].clone().into(),
        model.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}
