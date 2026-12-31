use ares_core::{
    ConfigOverrides, ModelFileDecisions, Placement, PlaterSession, ProfileSliceRequest, SliceError,
    read_model_file,
};

pub type Input<'a> = (&'a str, &'a [u8]);

const CATALOG: &str = r#"{"vendors":[{"id":"Acme","index":{"name":"Acme","machine_model_list":[{"name":"A1","sub_path":"model.json"}],"machine_list":[{"sub_path":"machine.json"}],"process_list":[{"sub_path":"process.json"}],"filament_list":[{"sub_path":"filament.json"}]},"files":{"model.json":{"name":"A1","nozzle_diameter":"0.4"},"machine.json":{"type":"machine","name":"A1","from":"system","instantiation":"true","printer_model":"A1","printer_variant":"0.4","nozzle_diameter":[0.4],"printable_area":["0x0","256x0","256x256","0x256"]},"process.json":{"type":"process","name":"Standard","from":"system","instantiation":"true","layer_height":"0.2"},"filament.json":{"type":"filament","name":"PLA","from":"system","instantiation":"true","filament_diameter":[1.75]}}}],"imports":[]}"#;
const SELECTION: &str = r#"{"machine":"A1","process":"Standard","filaments":["PLA"]}"#;

pub fn load_default_session(
    files: &[Input<'_>],
    merge_files: bool,
    auto_drop: bool,
) -> Result<PlaterSession, SliceError> {
    let overrides = ConfigOverrides::default();
    load_session(
        files,
        merge_files,
        auto_drop,
        ProfileSliceRequest {
            filename: files[0].0,
            catalog_json: CATALOG,
            selection_json: SELECTION,
            plate: Some(1),
            overrides: &overrides,
            placement: Placement::Center,
        },
    )
}

pub fn load_session<'a>(
    files: &[Input<'_>],
    merge_files: bool,
    auto_drop: bool,
    request: ProfileSliceRequest<'a>,
) -> Result<PlaterSession, SliceError> {
    let mut session = PlaterSession::load_empty_with_profiles(request)?;
    let loaded = files
        .iter()
        .map(|(name, bytes)| {
            read_model_file(name, bytes).map(|loaded| (loaded, ModelFileDecisions::default()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let prepared = session.prepare_geometry_files(loaded, merge_files, auto_drop)?;
    let answers = vec![false; prepared.questions().len()];
    session.add_geometry_files(prepared, answers)?;
    Ok(session)
}
