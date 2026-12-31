//! SVG volume lifecycle, warnings and 3MF round-trip (`GLGizmoSVG.cpp`,
//! `EmbossJob.cpp`, `bbs_3mf.cpp`). Slice D2.
use std::fs;
use std::path::Path;

use ares_core::plater::{SvgMirrorAxis, SvgSource, SvgVolumeUpdate};
use ares_core::{ConfigOverrides, PlaterSession, ProjectVolumeType};
use zip::ZipArchive;

use crate::runner::native_command::Command;
use crate::{OrcaRunner, golden, runner::repo_root};

const BASE: &str = "tests/parity/saved-nonordinary-volumes/negative.3mf";
const STAR: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="20mm" viewBox="0 0 20 20"><path d="M10 1 L12.6 7.2 L19.3 7.8 L14.2 12.2 L15.8 18.8 L10 15.3 L4.2 18.8 L5.8 12.2 L0.7 7.8 L7.4 7.2 Z" fill="#2f6fbe"/></svg>"##;
const WARN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="20mm" viewBox="0 0 20 20"><path d="M2 2 H18 V18 H2 Z" fill="#b33" opacity="0.4"/><path d="M4 10 H16" fill="none" stroke="#222" stroke-width="0.001"/></svg>"##;
const EMPTY: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="20mm"></svg>"#;

#[test]
fn svg_warnings_use_original_messages_and_clear_on_change() {
    let mut session = PlaterSession::load(fs::read(repo_root().join(BASE)).unwrap()).unwrap();
    let object = session
        .add_svg_object(SvgSource::new(WARN.as_bytes(), "warning.svg"), None)
        .unwrap();
    let settings = session.svg_volume_settings(object, 0).unwrap().unwrap();
    let joined = settings.warnings.join("\n");
    assert!(
        joined.contains("Fill of shape () contains unsupported: Opacity (0.4)."),
        "{joined}"
    );
    assert!(
        joined.contains("Stroke of shape () is too thin (minimal width is 0.001 mm)."),
        "{joined}"
    );
    assert!(
        session
            .change_svg_file(object, 0, SvgSource::new(STAR.as_bytes(), "star.svg"))
            .unwrap()
    );
    assert!(
        session
            .svg_volume_settings(object, 0)
            .unwrap()
            .unwrap()
            .warnings
            .is_empty()
    );
}

#[test]
fn svg_volume_lifecycle_saves_and_round_trips_with_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let base = fs::read(repo_root().join(BASE)).unwrap();
    let mut session = PlaterSession::load(base).unwrap();

    let bad = session
        .add_svg_object(SvgSource::new(STAR.as_bytes(), "star.png"), None)
        .unwrap_err();
    assert_eq!(
        bad.to_string(),
        "Filename has to end with \".svg\" but you selected star.png"
    );
    let empty = session
        .add_svg_object(SvgSource::new(EMPTY.as_bytes(), "empty.svg"), None)
        .unwrap_err();
    assert_eq!(
        empty.to_string(),
        "SVG file does NOT contain a single path to be embossed (empty.svg)."
    );

    let object = session
        .add_svg_object(
            SvgSource::new(STAR.as_bytes(), "star.svg"),
            Some([60.0, 60.0]),
        )
        .unwrap();
    let first = session.svg_volume_settings(object, 0).unwrap().unwrap();
    assert_eq!(first.depth, 10.0);
    assert_eq!(first.path, "star.svg");
    assert!(
        first.path_in_3mf.ends_with("star.svg"),
        "{}",
        first.path_in_3mf
    );
    assert!(
        first.width > 1.0 && first.height > 1.0,
        "{} x {}",
        first.width,
        first.height
    );
    assert!(first.warnings.is_empty());
    assert_eq!(
        session.svg_volume_file(object, 0).unwrap().as_deref(),
        Some(STAR.as_bytes())
    );

    let update = SvgVolumeUpdate {
        depth: 2.5,
        width: Some(first.width * 2.0),
        height: Some(first.height * 2.0),
    };
    assert!(session.update_svg_volume(object, 0, &update).unwrap());
    let scaled = session.svg_volume_settings(object, 0).unwrap().unwrap();
    assert_eq!(scaled.depth, 2.5);
    assert!(
        (scaled.width - first.width * 2.0).abs() < 1e-3,
        "{}",
        scaled.width
    );
    assert!(
        (scaled.height - first.height * 2.0).abs() < 1e-3,
        "{}",
        scaled.height
    );
    assert!(
        session
            .mirror_svg_volume(object, 0, SvgMirrorAxis::X)
            .unwrap()
    );
    assert!(
        session
            .mirror_svg_volume(object, 0, SvgMirrorAxis::Y)
            .unwrap()
    );

    let volume = session
        .add_svg_volume(
            0,
            ProjectVolumeType::NegativeVolume,
            SvgSource::new(STAR.as_bytes(), "/other/star.svg"),
            None,
        )
        .unwrap();
    let second = session.svg_volume_settings(0, volume).unwrap().unwrap();
    assert!(
        second.path_in_3mf.ends_with("star_2.svg"),
        "{}",
        second.path_in_3mf
    );
    assert!(
        session
            .change_svg_file(0, volume, SvgSource::new(WARN.as_bytes(), "warning.svg"))
            .unwrap()
    );
    let changed = session.svg_volume_settings(0, volume).unwrap().unwrap();
    assert_eq!(changed.path, "warning.svg");
    assert!(
        changed.path_in_3mf.ends_with("warning.svg"),
        "{}",
        changed.path_in_3mf
    );
    assert!(changed.warnings.join("\n").contains("Opacity (0.4)"));
    let volume = session
        .set_svg_volume_type(0, volume, ProjectVolumeType::ParameterModifier)
        .unwrap();
    assert_eq!(
        session
            .svg_volume_settings(0, volume)
            .unwrap()
            .unwrap()
            .depth,
        10.0
    );

    session.forget_svg_path(0, volume).unwrap();
    let forgotten = session.svg_volume_settings(0, volume).unwrap().unwrap();
    assert_eq!(forgotten.path, "");
    assert!(forgotten.path_in_3mf.ends_with("warning.svg"));
    assert_eq!(
        session.svg_volume_file(0, volume).unwrap().as_deref(),
        Some(WARN.as_bytes())
    );
    session.save_svg_as(0, volume, "saved.svg").unwrap();
    let saved_as = session.svg_volume_settings(0, volume).unwrap().unwrap();
    assert_eq!(saved_as.path, "saved.svg");
    assert!(
        saved_as.path_in_3mf.ends_with("saved.svg"),
        "{}",
        saved_as.path_in_3mf
    );
    let before_bake = session.save_project(&ConfigOverrides::default()).unwrap();
    {
        let mut archive = ZipArchive::new(std::io::Cursor::new(&before_bake)).unwrap();
        assert!(
            archive.by_name("3D/saved.svg").is_ok(),
            "saved.svg member missing"
        );
        let mut config = String::new();
        {
            use std::io::Read;
            archive
                .by_name("Metadata/model_settings.config")
                .unwrap()
                .read_to_string(&mut config)
                .unwrap();
        }
        assert!(config.contains(r#"filepath3mf="3D/saved.svg""#), "{config}");
        assert!(config.contains(r#"filepath3mf="3D/star.svg""#), "{config}");
        assert!(config.contains(r#"depth="2.5""#), "{config}");
    }
    assert!(session.bake_svg_volume(0, volume).unwrap());
    assert!(session.svg_volume_settings(0, volume).unwrap().is_none());

    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let saved_path = root.join("web-saved.3mf");
    fs::write(&saved_path, &saved).unwrap();
    {
        let mut archive = ZipArchive::new(std::io::Cursor::new(&saved)).unwrap();
        assert!(
            archive.by_name("3D/saved.svg").is_err(),
            "baked SVG member should be gone"
        );
        assert!(
            archive.by_name("3D/star.svg").is_ok(),
            "star.svg member missing"
        );
        let mut config = String::new();
        {
            use std::io::Read;
            archive
                .by_name("Metadata/model_settings.config")
                .unwrap()
                .read_to_string(&mut config)
                .unwrap();
        }
        assert!(
            !config.contains(r#"filepath3mf="3D/saved.svg""#),
            "{config}"
        );
        assert!(config.contains(r#"filepath3mf="3D/star.svg""#), "{config}");
        assert!(config.contains(r#"depth="2.5""#), "{config}");
    }

    let reloaded = PlaterSession::load(saved).unwrap();
    let restored = reloaded.svg_volume_settings(object, 0).unwrap().unwrap();
    assert_eq!(restored.depth, 2.5);
    assert!((restored.width - scaled.width).abs() < 1e-6);
    assert_eq!(
        reloaded.svg_volume_file(object, 0).unwrap().as_deref(),
        Some(STAR.as_bytes())
    );
    assert!(reloaded.svg_volume_settings(0, volume).unwrap().is_none());

    let native_dir = root.join("native-export");
    fs::create_dir_all(&native_dir).unwrap();
    let exported = Command::new(runner.bin())
        .current_dir(&native_dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args([
            "--arrange",
            "0",
            "--orient",
            "0",
            "--export-3mf",
            "native.3mf",
        ])
        .arg(&saved_path)
        .output()
        .unwrap();
    assert!(
        exported.status.success(),
        "Native export of the web-saved SVG project failed: {}",
        String::from_utf8_lossy(&exported.stderr)
    );
    let native_saved = fs::read(native_dir.join("native.3mf")).unwrap();
    let native_reloaded = PlaterSession::load(native_saved).unwrap();
    let from_native = native_reloaded
        .svg_volume_settings(object, 0)
        .unwrap()
        .unwrap();
    assert_eq!(from_native.depth, 2.5);
    assert_eq!(from_native.path, "star.svg");
    assert_eq!(
        native_reloaded
            .svg_volume_file(object, 0)
            .unwrap()
            .as_deref(),
        Some(STAR.as_bytes())
    );

    let native_gcode = run_slice(runner.bin(), &saved_path, &root.join("native-slice"));
    let ares_gcode = run_slice(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &saved_path,
        &root.join("ares-slice"),
    );
    golden::compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode).unwrap();
}

fn run_slice(bin: &Path, input: &Path, output_dir: &Path) -> Vec<u8> {
    fs::create_dir_all(output_dir).unwrap();
    let output = Command::new(bin)
        .current_dir(output_dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--slice", "0", "--outputdir"])
        .arg(output_dir)
        .arg(input)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "slice of {input:?} by {bin:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::read(output_dir.join("plate_1.gcode")).unwrap()
}
