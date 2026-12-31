use super::common::*;

/// The browser Save Project route (`export_project_3mf` → `project/export/scene.rs`)
/// keeps the texture-displacement paint attributes, volume metadata, JSON and PNG.
#[test]
fn project_scene_export_keeps_texture_displacement() {
    let input = fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/parity/saved-texture-displacement/tex-ref.3mf"),
    )
    .unwrap();
    let project = ares_core::load_project(&input).unwrap();
    let output = ares_core::export_project_3mf(&project).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(output)).unwrap();
    let names: Vec<String> = archive.file_names().map(str::to_owned).collect();
    let json = names
        .iter()
        .find(|name| name.starts_with("Metadata/texture_displacement/") && name.ends_with(".json"))
        .expect("texture displacement JSON");
    let png = names
        .iter()
        .find(|name| name.starts_with("Metadata/texture_displacement/") && name.ends_with(".png"))
        .expect("texture displacement PNG");
    let id = json
        .strip_prefix("Metadata/texture_displacement/")
        .and_then(|name| name.strip_suffix(".json"))
        .unwrap();
    assert_eq!(png, &format!("Metadata/texture_displacement/{id}_0.png"));
    let mut json_text = String::new();
    std::io::Read::read_to_string(&mut archive.by_name(json).unwrap(), &mut json_text).unwrap();
    assert!(json_text.contains(&format!("\"path_in_3mf\":\"{png}\"")));
    let mut png_bytes = Vec::new();
    std::io::Read::read_to_end(&mut archive.by_name(png).unwrap(), &mut png_bytes).unwrap();
    let mut original = zip::ZipArchive::new(std::io::Cursor::new(input)).unwrap();
    let original_png = original
        .file_names()
        .find(|name| name.starts_with("Metadata/texture_displacement/") && name.ends_with(".png"))
        .unwrap()
        .to_owned();
    let mut expected_png = Vec::new();
    std::io::Read::read_to_end(
        &mut original.by_name(&original_png).unwrap(),
        &mut expected_png,
    )
    .unwrap();
    assert_eq!(png_bytes, expected_png);
    let mut settings = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("Metadata/model_settings.config").unwrap(),
        &mut settings,
    )
    .unwrap();
    assert!(settings.contains(&format!("key=\"texture_displacement\" value=\"{json}\"")));
    let mut painted = false;
    for name in &names {
        if name.starts_with("3D/Objects/") && name.ends_with(".model") {
            let mut text = String::new();
            std::io::Read::read_to_string(&mut archive.by_name(name).unwrap(), &mut text).unwrap();
            painted |= text.contains("paint_texture_0=\"4\"");
        }
    }
    assert!(painted, "paint_texture_0 survives the scene export");
}
