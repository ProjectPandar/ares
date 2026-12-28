use ares_core::plugin::{PluginCapability, PluginOptionKind};
use sha2::{Digest as _, Sha256};

use crate::{Entry, LoadError, PluginDeclaration, admission::Profile, load};

pub const MAX_RUNNER_BYTES: usize = 2 << 20;
pub const MAX_JS_SOURCE_BYTES: usize = 1 << 20;
pub const JS_RUNNER_FILE: &str = "ares-gcode-js-runner.wasm";
const RUNNER_SHA256: [u8; 32] = [
    0x4f, 0x49, 0x13, 0x30, 0x05, 0x7e, 0x49, 0x3b, 0x4c, 0x4e, 0x1b, 0x4e, 0x45, 0x63, 0x1f, 0x81,
    0xa0, 0x3d, 0xb0, 0x48, 0xea, 0x23, 0xf6, 0x08, 0xdf, 0x55, 0x01, 0x48, 0xe2, 0xcd, 0xaa, 0x52,
];

/// Attach UTF-8 JavaScript to the final G-code hook with the pinned runner asset.
///
/// # Errors
/// Rejects an oversized source or an invalid, mismatched, or uncompilable runner.
pub fn load_js_gcode_plugin(
    runner: &[u8],
    source: &str,
    declaration: PluginDeclaration,
) -> Result<PluginCapability, LoadError> {
    load_javascript(runner, source, declaration, Entry::GCode)
}

/// Validate a UTF-8 JSON plugin declaration for a JavaScript attachment.
///
/// # Errors
/// Rejects declarations that exceed the size limit, fail JSON parsing,
/// or declare duplicate or invalid options.
pub fn validate_js_declaration(declaration_json: &[u8]) -> Result<(), LoadError> {
    PluginDeclaration::parse(declaration_json).map(|_| ())
}

/// Attach JavaScript to the step named in its declaration (final G-code by default).
///
/// # Errors
/// Rejects an invalid declaration or a source or runner that fails admission.
pub fn load_js_plugin(
    runner: &[u8],
    source: &str,
    declaration_json: &[u8],
) -> Result<PluginCapability, LoadError> {
    let (declaration, entry) = PluginDeclaration::parse(declaration_json)?;
    load_javascript(runner, source, declaration, entry)
}

fn load_javascript(
    runner: &[u8],
    source: &str,
    declaration: PluginDeclaration,
    entry: Entry,
) -> Result<PluginCapability, LoadError> {
    if source.len() > MAX_JS_SOURCE_BYTES {
        return Err(LoadError(
            "JavaScript plugin source exceeds the size limit".into(),
        ));
    }
    if runner.len() > MAX_RUNNER_BYTES || Sha256::digest(runner)[..] != RUNNER_SHA256 {
        return Err(LoadError(
            "JavaScript runner asset does not match the release digest".into(),
        ));
    }
    let keys: Vec<_> = declaration
        .options
        .iter()
        .filter_map(|option| {
            if !matches!(option.kind, PluginOptionKind::Integer { .. }) {
                return None;
            }
            crate::options::SCOPES
                .iter()
                .find(|(scope, _)| *scope == option.scope)
                .map(|(_, name)| (*name, &option.key))
        })
        .collect();
    let keys = serde_json::to_vec(&keys).map_err(|error| LoadError(error.to_string()))?;
    let mut arguments = Vec::with_capacity(8 + source.len() + keys.len());
    for field in [source.as_bytes(), &keys] {
        arguments.extend_from_slice(&(field.len() as u32).to_le_bytes());
        arguments.extend_from_slice(field);
    }
    load(runner, declaration, Profile::Runner, arguments, entry)
}
