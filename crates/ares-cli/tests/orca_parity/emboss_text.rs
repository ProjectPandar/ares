//! Text emboss core parity against pinned OrcaSlicer 2.5.5 `Emboss.cpp`:
//! 2D glyphs, alignment/healing and flat orthographic meshes through the chain probe.

use std::path::{Path, PathBuf};
use std::process::Command;

use ares_core::emboss::{
    EmbossFont, HorizontalAlign, TextMeshOptions, TextShapeOptions, VerticalAlign, text_shape,
    text_to_mesh,
};
use serde_json::{Value, json};

use crate::runner::repo_root;

#[path = "emboss_text/cases.rs"]
mod cases;

use cases::{
    FONT, FontSource, OTF, ares_expolygons, build_ttc, canonical_triangles, cases, fonts_root,
    glyph_meta, json_expolygons, shape_options,
};

fn run_probe(probe: &Path, requests: &[Value]) -> Vec<Value> {
    let dir = std::env::temp_dir().join(format!("ares-emboss-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let input = requests
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(dir.join("requests.jsonl"), input).unwrap();
    let output = Command::new(probe)
        .stdin(std::fs::File::open(dir.join("requests.jsonl")).unwrap())
        .output()
        .unwrap();
    std::fs::write(dir.join("oracle.stderr"), &output.stderr).unwrap();
    assert!(output.status.success(), "emboss probe failed: {dir:?}");
    std::str::from_utf8(&output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn text_emboss_shape_and_mesh_match_original_emboss() {
    let Some(probe) = crate::native_environment::binary("ARES_EMBOSS_TEXT_BIN") else {
        return;
    };
    let fonts = fonts_root();
    let dir = std::env::temp_dir().join(format!("ares-emboss-fonts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ttc_path = dir.join("pair.ttc");
    std::fs::write(
        &ttc_path,
        build_ttc(
            &std::fs::read(fonts.join("Sarabun-Medium.ttf")).unwrap(),
            &std::fs::read(fonts.join("Sarabun-SemiBold.ttf")).unwrap(),
        ),
    )
    .unwrap();
    let cases = cases();
    let mut requests = Vec::new();
    let mut font_paths: Vec<PathBuf> = Vec::new();
    for case in &cases {
        let path = match case.font {
            FontSource::Bundled(name) => fonts.join(name),
            FontSource::Otf => repo_root().join(OTF),
            FontSource::Ttc => ttc_path.clone(),
        };
        font_paths.push(path.clone());
        requests.push(json!({
            "font": path,
            "text": case.text,
            "height": case.height,
            "char_gap": case.char_gap,
            "line_gap": case.line_gap,
            "boldness": case.boldness,
            "skew": case.skew,
            "collection": case.collection,
            "horizontal": match case.horizontal {
                HorizontalAlign::Left => "left",
                HorizontalAlign::Center => "center",
                HorizontalAlign::Right => "right",
            },
            "vertical": match case.vertical {
                VerticalAlign::Top => "top",
                VerticalAlign::Center => "center",
                VerticalAlign::Bottom => "bottom",
            },
            "depth": case.depth,
            "is_outside": case.is_outside,
            "from_surface": case.from_surface,
        }));
    }
    let responses = run_probe(probe.as_ref(), &requests);
    assert_eq!(responses.len(), cases.len());
    for ((case, response), font_path) in cases.iter().zip(&responses).zip(&font_paths) {
        if let Some(error) = response.get("error") {
            panic!("{}: probe error: {error}", case.name);
        }
        let font_data = std::fs::read(font_path).unwrap();
        let mut font = EmbossFont::load(&font_data).unwrap();
        let shape_options = shape_options(case);
        let actual = text_shape(case.text, &mut font, &shape_options)
            .unwrap_or_else(|error| panic!("{}: Ares text_shape failed: {error:?}", case.name));
        let native_shapes = response["shapes"].as_array().unwrap();
        assert_eq!(
            native_shapes.len(),
            actual.glyphs.len(),
            "{}: glyph count",
            case.name
        );
        assert_eq!(
            glyph_meta(&actual),
            native_shapes
                .iter()
                .map(|glyph| (
                    glyph["id"].as_u64().unwrap() as u32,
                    glyph["is_healed"].as_bool().unwrap(),
                ))
                .collect::<Vec<_>>(),
            "{}: glyph metadata",
            case.name
        );
        for (glyph, native) in actual.glyphs.iter().zip(native_shapes) {
            assert_eq!(
                ares_expolygons(&glyph.expolygons),
                json_expolygons(&native["expolygons"]),
                "{}: glyph {} shape",
                case.name,
                glyph.id
            );
        }
        assert_eq!(
            ares_expolygons(&actual.final_expolygons),
            json_expolygons(&response["final"]),
            "{}: final expolygons",
            case.name
        );
        assert_eq!(
            actual.is_healed, response["final_is_healed"],
            "{}: healed flag",
            case.name
        );
        let options = TextMeshOptions {
            shape: shape_options,
            depth: case.depth,
            is_outside: case.is_outside,
            from_surface: case.from_surface,
        };
        let mesh = text_to_mesh(case.text, &mut font, &options)
            .unwrap_or_else(|error| panic!("{}: Ares text_to_mesh failed: {error:?}", case.name));
        let native_vertices: Vec<[f32; 3]> = response["mesh"]["vertices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|point| {
                let point = point.as_array().unwrap();
                [
                    point[0].as_f64().unwrap() as f32,
                    point[1].as_f64().unwrap() as f32,
                    point[2].as_f64().unwrap() as f32,
                ]
            })
            .collect();
        let native_indices: Vec<[u32; 3]> = response["mesh"]["indices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|triangle| {
                let triangle = triangle.as_array().unwrap();
                [
                    triangle[0].as_u64().unwrap() as u32,
                    triangle[1].as_u64().unwrap() as u32,
                    triangle[2].as_u64().unwrap() as u32,
                ]
            })
            .collect();
        assert_eq!(
            mesh.vertices, native_vertices,
            "{}: mesh vertices",
            case.name
        );
        assert_eq!(
            canonical_triangles(&mesh.vertices, &mesh.indices),
            canonical_triangles(&native_vertices, &native_indices),
            "{}: mesh triangles",
            case.name
        );
    }
}

#[test]
fn emboss_font_reuses_glyphs_and_clears_cache_on_style_changes() {
    let fonts = fonts_root();
    let data = std::fs::read(fonts.join(FONT)).unwrap();
    let mut font = EmbossFont::load(&data).unwrap();
    let mut options = TextShapeOptions::default();
    let _ = text_shape("AbA", &mut font, &options).unwrap();
    assert_eq!(font.cached_glyph_count(), 2);
    let _ = text_shape("A", &mut font, &options).unwrap();
    assert_eq!(font.cached_glyph_count(), 2);
    let check = |font: &mut EmbossFont,
                 options: &TextShapeOptions,
                 changed: TextShapeOptions,
                 name: &str| {
        let _ = text_shape("Ab", font, options).unwrap();
        assert_eq!(font.cached_glyph_count(), 2, "{name}: baseline");
        let _ = text_shape("A", font, &changed).unwrap();
        assert_eq!(font.cached_glyph_count(), 1, "{name}: cache cleared");
    };
    let changed = TextShapeOptions {
        height: 11.0,
        ..options.clone()
    };
    check(&mut font, &options, changed.clone(), "height");
    options = changed;
    let changed = TextShapeOptions {
        char_gap: Some(20),
        ..options.clone()
    };
    check(&mut font, &options, changed.clone(), "char_gap");
    options = changed;
    let changed = TextShapeOptions {
        line_gap: Some(15),
        ..options.clone()
    };
    check(&mut font, &options, changed.clone(), "line_gap");
    options = changed;
    let changed = TextShapeOptions {
        boldness: Some(0.1),
        ..options.clone()
    };
    check(&mut font, &options, changed.clone(), "boldness");
    options = changed;
    options.skew = Some(0.2);
    let _ = text_shape("Ab", &mut font, &options).unwrap();
    assert_eq!(font.cached_glyph_count(), 2);
    options.skew = Some(-0.2);
    let _ = text_shape("A", &mut font, &options).unwrap();
    assert_eq!(font.cached_glyph_count(), 1);

    let dir = std::env::temp_dir().join(format!("ares-emboss-cache-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ttc_path = dir.join("pair.ttc");
    std::fs::write(
        &ttc_path,
        build_ttc(
            &std::fs::read(fonts.join("Sarabun-Medium.ttf")).unwrap(),
            &std::fs::read(fonts.join("Sarabun-SemiBold.ttf")).unwrap(),
        ),
    )
    .unwrap();
    let mut collection_font = EmbossFont::load(&std::fs::read(ttc_path).unwrap()).unwrap();
    assert_eq!(collection_font.collection_count(), 2);
    let mut collection_options = TextShapeOptions::default();
    let _ = text_shape("Ab", &mut collection_font, &collection_options).unwrap();
    assert_eq!(collection_font.cached_glyph_count(), 2);
    collection_options.collection = 1;
    let _ = text_shape("A", &mut collection_font, &collection_options).unwrap();
    assert_eq!(collection_font.cached_glyph_count(), 1);
    collection_font.clear_cache();
    assert_eq!(collection_font.cached_glyph_count(), 0);
}
