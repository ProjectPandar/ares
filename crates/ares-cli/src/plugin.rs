use std::{
    env,
    fs::File,
    io::{self, Read as _},
    path::{Path, PathBuf},
};

use ares_core::plugin::PluginSliceSession;
use ares_plugin_host::{
    JS_RUNNER_FILE, MAX_DECLARATION_BYTES, MAX_JS_SOURCE_BYTES, MAX_MODULE_BYTES, MAX_RUNNER_BYTES,
    PluginDeclaration, load_gcode_plugin, load_js_plugin, validate_js_declaration,
};

#[derive(clap::Args, Default)]
pub(crate) struct PluginArgs {
    /// Attach a binary WASM final G-code plugin to this 3MF slice.
    #[arg(
        long = "ares-wasm-plugin",
        value_name = "WASM",
        requires = "plugin_declaration",
        group = "plugin_source"
    )]
    wasm_plugin: Option<PathBuf>,
    /// Attach a JavaScript plugin to this 3MF slice.
    #[arg(
        long = "ares-js-plugin",
        value_name = "SOURCE",
        requires = "plugin_declaration",
        group = "plugin_source",
        conflicts_with = "wasm_plugin"
    )]
    js_plugin: Option<PathBuf>,
    /// JSON declaration for the attached plugin.
    #[arg(
        long = "ares-plugin-declaration",
        value_name = "JSON",
        requires = "plugin_source"
    )]
    plugin_declaration: Option<PathBuf>,
}

impl PluginArgs {
    pub(crate) fn requested(&self) -> bool {
        self.wasm_plugin.is_some() || self.js_plugin.is_some()
    }

    pub(crate) fn load(&self) -> io::Result<Option<PluginSliceSession>> {
        let Some(declaration) = self.plugin_declaration.as_deref() else {
            return Ok(None);
        };
        let config = read_bounded(declaration, MAX_DECLARATION_BYTES)?;
        let capability = if let Some(module) = self.wasm_plugin.as_deref() {
            let config = PluginDeclaration::from_json(&config)
                .map_err(|error| file_error(declaration, io::ErrorKind::InvalidData, error))?;
            let wasm = read_bounded(module, MAX_MODULE_BYTES)?;
            load_gcode_plugin(&wasm, config)
                .map_err(|error| file_error(module, io::ErrorKind::InvalidData, error))?
        } else {
            validate_js_declaration(&config)
                .map_err(|error| file_error(declaration, io::ErrorKind::InvalidData, error))?;
            let path = self.js_plugin.as_deref().unwrap();
            let bytes = read_bounded(path, MAX_JS_SOURCE_BYTES)?;
            let source = std::str::from_utf8(&bytes)
                .map_err(|error| file_error(path, io::ErrorKind::InvalidData, error))?;
            let runner = env::current_exe()?.with_file_name(JS_RUNNER_FILE);
            let wasm = read_bounded(&runner, MAX_RUNNER_BYTES)?;
            load_js_plugin(&wasm, source, &config)
                .map_err(|error| file_error(&runner, io::ErrorKind::InvalidData, error))?
        };
        Ok(Some(PluginSliceSession::new(vec![capability])))
    }
}

pub(crate) fn supports(args: &crate::SliceArgs) -> bool {
    let [input] = args.inputs.as_slice() else {
        return false;
    };
    crate::input_extension(input).as_deref() == Some("3mf")
        && args.selection.is_none()
        && args.export_stl.is_none()
        && args.export_stls.is_none()
        && args.repair != Some(true)
        && !crate::assembly::requested(args)
}

pub(crate) fn unsupported_route() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "plugin attachments require a single-plate 3MF slice to G-code",
    )
}

fn read_bounded(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    File::open(path)
        .and_then(|file| file.take(limit as u64 + 1).read_to_end(&mut data))
        .map_err(|error| file_error(path, error.kind(), error))?;
    if data.len() > limit {
        return Err(file_error(
            path,
            io::ErrorKind::InvalidData,
            format_args!("file exceeds the {limit}-byte limit"),
        ));
    }
    Ok(data)
}

fn file_error(path: &Path, kind: io::ErrorKind, error: impl std::fmt::Display) -> io::Error {
    io::Error::new(kind, format!("plugin file {}: {error}", path.display()))
}
