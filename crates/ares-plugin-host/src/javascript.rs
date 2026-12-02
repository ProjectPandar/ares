use ares_core::plugin::{PluginCapability, PluginOptionKind};
use sha2::{Digest as _, Sha256};

use crate::{LoadError, PluginDeclaration, admission::Profile, load};

pub const MAX_RUNNER_BYTES: usize = 2 << 20;
pub const MAX_JS_SOURCE_BYTES: usize = 1 << 20;
pub const JS_RUNNER_FILE: &str = "ares-gcode-js-runner.wasm";
const RUNNER_SHA256: [u8; 32] = [
    0x64, 0x5c, 0x8c, 0x6a, 0xb5, 0xe2, 0x56, 0x66, 0xf4, 0xd8, 0xce, 0xbb, 0x8f, 0x68, 0xf5, 0x29,
    0x6e, 0x2d, 0x75, 0xf0, 0x90, 0xe7, 0x71, 0xe4, 0x86, 0x58, 0x4a, 0xf9, 0x7e, 0x63, 0xe4, 0xba,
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
    load(runner, declaration, Profile::Runner, arguments)
}
