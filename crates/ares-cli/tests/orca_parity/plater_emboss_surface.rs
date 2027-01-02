//! Slice E: per-glyph projection and from-surface distance in the plater session,
//! saved and reopened against the original (`TextLines.cpp`, `EmbossJob.cpp`,
//! `GLGizmoEmboss.cpp`, `GLGizmoSVG.cpp`, `bbs_3mf.cpp`).

use std::io::Read;
use std::process::Command;

use ares_core::plater::{SvgSource, SvgVolumeUpdate, TextVolumeSettings};
use ares_core::{ConfigOverrides, PlaterSession, ProjectVolumeType, Transform3d};
use zip::ZipArchive;

use super::assert_oracle_like_native;
use crate::runner::repo_root;

const PRISM: &str = "tests/parity/planar-cut/cut-prism.3mf";
const FONT_PATH: &str = "HarmonyOS_Sans_SC_Regular.ttf";
const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="4mm" height="4mm" viewBox="0 0 4 4"><path d="M0 0 H4 V4 H0 Z"/></svg>"##;

fn font_bytes() -> Vec<u8> {
    std::fs::read(
        repo_root()
            .join("OrcaSlicer/resources/fonts")
            .join(FONT_PATH),
    )
    .unwrap()
}

fn session() -> PlaterSession {
    let mut session = PlaterSession::load(std::fs::read(repo_root().join(PRISM)).unwrap()).unwrap();
    session
        .register_text_font(FONT_PATH, &font_bytes())
        .unwrap();
    session
}

fn settings(text: &str) -> TextVolumeSettings {
    let mut settings = TextVolumeSettings::file_font(text, FONT_PATH, 6.0);
    settings.style.name = "HarmonyOS Sans SC".into();
    settings
}

fn on_top_of_prism() -> Transform3d {
    Transform3d::parse_3mf("1 0 0 0 1 0 0 0 1 0 0 6").unwrap()
}

fn volume_z(session: &PlaterSession, object: usize, volume: usize) -> f64 {
    session.project().objects()[object].volumes()[volume]
        .transform()
        .to_column_major()[14]
}

fn instance_z(session: &PlaterSession, object: usize) -> f64 {
    session.project().objects()[object].instances()[0]
        .transform()
        .to_column_major()[14]
}

fn object_min_z(session: &PlaterSession, object: usize) -> f64 {
    let item = &session.project().objects()[object];
    let instance = item.instances()[0].transform();
    item.volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .flat_map(|volume| {
            let matrix = instance.then(volume.transform());
            volume
                .mesh()
                .vertices()
                .iter()
                .map(move |point| matrix.transform_point(*point).z)
        })
        .fold(f64::INFINITY, f64::min)
}

fn assert_distance(value: Option<f32>, expected: f32) {
    let value = value.unwrap();
    assert!((value - expected).abs() < 1e-4, "{value} != {expected}");
}

fn config_of(project: &[u8]) -> String {
    let mut archive = ZipArchive::new(std::io::Cursor::new(project)).unwrap();
    let mut text = String::new();
    archive
        .by_name("Metadata/model_settings.config")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

fn native_export(
    bin: &std::path::Path,
    input: &std::path::Path,
    output: &std::path::Path,
) -> Vec<u8> {
    let dir = output.parent().unwrap();
    std::fs::create_dir_all(dir).unwrap();
    let status = Command::new(bin)
        .current_dir(dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--arrange", "0", "--orient", "0", "--export-3mf"])
        .arg(output.file_name().unwrap())
        .arg(input)
        .status()
        .unwrap();
    assert!(status.success(), "native export of {input:?} failed");
    std::fs::read(output).unwrap()
}

#[test]
fn emboss_per_glyph_volume_saves_reopens_and_slices_like_native() {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut session = session();
    let mut text = settings("Hi");
    let volume = session
        .add_text_volume(
            0,
            ProjectVolumeType::ModelPart,
            &text,
            Some(on_top_of_prism()),
        )
        .unwrap();
    let flat = session.text_volume_settings(0, volume).unwrap().unwrap();
    assert!(!flat.style.prop.per_glyph);
    assert_eq!(flat.from_surface, None);
    text.style.prop.per_glyph = true;
    assert!(session.update_text_volume(0, volume, &text).unwrap());
    let per_glyph = session.text_volume_settings(0, volume).unwrap().unwrap();
    assert!(per_glyph.style.prop.per_glyph);
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let config = config_of(&saved);
    assert!(config.contains(r#"per_glyph="1""#), "{config}");

    let mut reloaded = PlaterSession::load(saved.clone()).unwrap();
    assert!(
        reloaded
            .text_volume_settings(0, volume)
            .unwrap()
            .unwrap()
            .style
            .prop
            .per_glyph
    );

    let root = runner.work_dir();
    let saved_path = root.join("web-per-glyph.3mf");
    std::fs::write(&saved_path, &saved).unwrap();
    let native = native_export(
        runner.bin(),
        &saved_path,
        &root.join("native-export/per-glyph.3mf"),
    );
    assert!(
        config_of(&native).contains(r#"per_glyph="1""#),
        "{}",
        config_of(&native)
    );
    let from_native = PlaterSession::load(native).unwrap();
    assert!(
        from_native
            .text_volume_settings(0, volume)
            .unwrap()
            .unwrap()
            .style
            .prop
            .per_glyph
    );

    assert_oracle_like_native("emboss-per-glyph-session", &mut reloaded, saved, 1);
}

#[test]
fn emboss_from_surface_saves_reopens_and_slices_like_native() {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut session = session();
    let volume = session
        .add_text_volume(
            0,
            ProjectVolumeType::ModelPart,
            &settings("Hi"),
            Some(on_top_of_prism()),
        )
        .unwrap();
    assert_eq!(
        session
            .text_volume_settings(0, volume)
            .unwrap()
            .unwrap()
            .from_surface,
        None
    );
    session
        .set_text_volume_from_surface(0, volume, Some(-0.5), None)
        .unwrap();
    let moved = session.text_volume_settings(0, volume).unwrap().unwrap();
    assert_distance(moved.from_surface, -0.5);
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert!(!config_of(&saved).contains("from_surface"));

    let mut reloaded = PlaterSession::load(saved.clone()).unwrap();
    assert_distance(
        reloaded
            .text_volume_settings(0, volume)
            .unwrap()
            .unwrap()
            .from_surface,
        -0.5,
    );

    let root = runner.work_dir();
    let saved_path = root.join("web-from-surface.3mf");
    std::fs::write(&saved_path, &saved).unwrap();
    let native = native_export(
        runner.bin(),
        &saved_path,
        &root.join("native-export/from-surface.3mf"),
    );
    let from_native = PlaterSession::load(native).unwrap();
    assert_distance(
        from_native
            .text_volume_settings(0, volume)
            .unwrap()
            .unwrap()
            .from_surface,
        -0.5,
    );
    assert_oracle_like_native("emboss-from-surface-session", &mut reloaded, saved, 1);
}

#[test]
fn svg_from_surface_saves_reopens_and_slices_like_native() {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut session = session();
    let volume = session
        .add_svg_volume(
            0,
            ProjectVolumeType::ModelPart,
            SvgSource::new(SVG.as_bytes(), "square.svg"),
            Some(on_top_of_prism()),
        )
        .unwrap();
    assert_eq!(
        session
            .svg_volume_settings(0, volume)
            .unwrap()
            .unwrap()
            .from_surface,
        None
    );
    session
        .set_svg_volume_from_surface(0, volume, Some(-0.5), None)
        .unwrap();
    let moved = session.svg_volume_settings(0, volume).unwrap().unwrap();
    assert_distance(moved.from_surface, -0.5);
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();

    let mut reloaded = PlaterSession::load(saved.clone()).unwrap();
    assert_distance(
        reloaded
            .svg_volume_settings(0, volume)
            .unwrap()
            .unwrap()
            .from_surface,
        -0.5,
    );

    let root = runner.work_dir();
    let saved_path = root.join("web-svg-from-surface.3mf");
    std::fs::write(&saved_path, &saved).unwrap();
    let native = native_export(
        runner.bin(),
        &saved_path,
        &root.join("native-export/svg-from-surface.3mf"),
    );
    let from_native = PlaterSession::load(native).unwrap();
    assert_distance(
        from_native
            .svg_volume_settings(0, volume)
            .unwrap()
            .unwrap()
            .from_surface,
        -0.5,
    );
    assert_oracle_like_native("svg-from-surface-session", &mut reloaded, saved, 1);
}

#[test]
fn from_surface_moves_by_the_previous_value() {
    let mut session = session();
    let mut text = settings("Hi");
    text.depth = 2.0;
    let text_volume = session
        .add_text_volume(
            0,
            ProjectVolumeType::ModelPart,
            &text,
            Some(on_top_of_prism()),
        )
        .unwrap();
    let start = volume_z(&session, 0, text_volume);
    session
        .set_text_volume_from_surface(0, text_volume, Some(4.0), None)
        .unwrap();
    assert!((volume_z(&session, 0, text_volume) - start - 4.0).abs() < 1e-4);
    session
        .set_text_volume_from_surface(0, text_volume, Some(3.0), Some(4.0))
        .unwrap();
    assert!((volume_z(&session, 0, text_volume) - start - 3.0).abs() < 1e-4);
    session
        .set_text_volume_from_surface(0, text_volume, None, Some(3.0))
        .unwrap();
    assert!((volume_z(&session, 0, text_volume) - start).abs() < 1e-4);

    let svg_volume = session
        .add_svg_volume(
            0,
            ProjectVolumeType::ModelPart,
            SvgSource::new(SVG.as_bytes(), "square.svg"),
            Some(on_top_of_prism()),
        )
        .unwrap();
    session
        .update_svg_volume(
            0,
            svg_volume,
            &SvgVolumeUpdate {
                depth: 2.0,
                width: None,
                height: None,
            },
        )
        .unwrap();
    let start = volume_z(&session, 0, svg_volume);
    session
        .set_svg_volume_from_surface(0, svg_volume, Some(4.0), None)
        .unwrap();
    assert!((volume_z(&session, 0, svg_volume) - start - 4.0).abs() < 1e-4);
    session
        .set_svg_volume_from_surface(0, svg_volume, Some(3.0), Some(4.0))
        .unwrap();
    assert!((volume_z(&session, 0, svg_volume) - start - 3.0).abs() < 1e-4);
    session
        .set_svg_volume_from_surface(0, svg_volume, None, Some(3.0))
        .unwrap();
    assert!((volume_z(&session, 0, svg_volume) - start).abs() < 1e-4);
}

#[test]
fn from_surface_lowest_text_move_drops_the_object_by_its_rule() {
    let mut session = session();
    let mut text = settings("Hi");
    text.depth = 2.0;
    let below = Transform3d::parse_3mf("1 0 0 0 1 0 0 0 1 0 0 -6").unwrap();
    let volume = session
        .add_text_volume(0, ProjectVolumeType::ModelPart, &text, Some(below))
        .unwrap();
    let start_volume = volume_z(&session, 0, volume);
    let start_instance = instance_z(&session, 0);
    let start_min = object_min_z(&session, 0);
    assert!(
        start_min.abs() < 1e-4,
        "object starts on the bed at {start_min}"
    );
    session
        .set_text_volume_from_surface(0, volume, Some(4.0), None)
        .unwrap();
    assert!((volume_z(&session, 0, volume) - start_volume - 4.0).abs() < 1e-4);
    let dropped = instance_z(&session, 0);
    assert!(
        dropped < start_instance - 1e-4,
        "the object was not dropped: instance {start_instance} -> {dropped}"
    );
    assert!(
        object_min_z(&session, 0).abs() < 1e-4,
        "object min z {} is not on the bed",
        object_min_z(&session, 0)
    );
}
