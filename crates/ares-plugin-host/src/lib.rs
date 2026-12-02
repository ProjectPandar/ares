//! Native and browser WASM adapters for the final G-code hook.

mod admission;
mod declaration;
mod javascript;
mod metering;
#[cfg(not(target_arch = "wasm32"))]
mod native_attachment;
mod options;
#[cfg(target_arch = "wasm32")]
#[path = "browser.rs"]
mod runtime;
#[cfg(not(target_arch = "wasm32"))]
#[path = "native.rs"]
mod runtime;

pub use declaration::MAX_DECLARATION_BYTES;
pub use javascript::{JS_RUNNER_FILE, MAX_JS_SOURCE_BYTES, MAX_RUNNER_BYTES, load_js_gcode_plugin};
#[cfg(not(target_arch = "wasm32"))]
pub use native_attachment::{AcceptedGCodeRevision, WatchedGCodeAttachment};

use std::{fmt, ops::Range};

use ares_core::plugin::{
    CapabilityReference, HookEdit, HookInput, PluginCapability, PluginError, PluginOption,
    PluginOptions, SlicingPipelineHook, SlicingPipelineStep,
};

use metering::{DEPTH_EXHAUSTED, EXHAUSTED, FUEL_EXPORT};
use options::OptionKeys;
use runtime::GuestModule;

/// Maximum size of an uninstrumented binary guest module.
pub const MAX_MODULE_BYTES: usize = 1 << 20;

const MEMORY: &str = "memory";
const ALLOC: &str = "ares_alloc_v1";
const POST_PROCESS: &str = "ares_gcode_post_process_v1";
const FUEL: i64 = 100_000_000;
/// Maximum input and replacement size for a hosted final G-code hook.
pub const MAX_GCODE_BYTES: usize = 24 << 20;

/// The project capability and typed options implemented by the guest module.
pub struct PluginDeclaration {
    pub reference: CapabilityReference,
    pub version: String,
    pub options: Vec<PluginOption>,
}

/// A guest could not be validated or compiled for the final G-code ABI.
#[derive(Debug)]
pub struct LoadError(String);

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LoadError {}

/// Load a binary core WASM module without executing guest code.
///
/// # Errors
/// Returns an error if the binary exceeds the module limit, cannot be validated
/// or compiled, or lacks the required memory and function exports.
pub fn load_gcode_plugin(
    wasm: &[u8],
    declaration: PluginDeclaration,
) -> Result<PluginCapability, LoadError> {
    load(wasm, declaration, admission::Profile::Guest, Vec::new())
}

/// Identifies the exact admitted module and declaration bytes of an attachment.
#[must_use]
pub fn gcode_attachment_revision(module: &[u8], declaration: &[u8]) -> String {
    use sha2::{Digest as _, Sha256};

    let mut hash = Sha256::new();
    hash.update(b"ares-gcode-attachment-v1");
    for bytes in [module, declaration] {
        hash.update((bytes.len() as u64).to_be_bytes());
        hash.update(bytes);
    }
    use std::fmt::Write as _;
    let mut revision = String::with_capacity(64);
    for byte in hash.finalize() {
        write!(revision, "{byte:02x}").expect("formatting into a String is infallible");
    }
    revision
}

fn load(
    wasm: &[u8],
    declaration: PluginDeclaration,
    profile: admission::Profile,
    arguments: Vec<u8>,
) -> Result<PluginCapability, LoadError> {
    let wasm = metering::instrument(wasm, profile)?;
    let module = GuestModule::compile(&wasm)?;
    let keys = OptionKeys::from_declarations(&declaration.options);
    Ok(PluginCapability {
        reference: declaration.reference,
        version: declaration.version,
        options: declaration.options,
        steps: vec![SlicingPipelineStep::GCodePostProcess],
        hook: Box::new(GCodeHook {
            module,
            keys,
            arguments,
        }),
    })
}

struct GCodeHook {
    module: GuestModule,
    keys: OptionKeys,
    arguments: Vec<u8>,
}

impl SlicingPipelineHook for GCodeHook {
    fn run(
        &mut self,
        input: HookInput<'_>,
        options: &PluginOptions,
    ) -> Result<HookEdit, PluginError> {
        let HookInput::GCodePostProcess(gcode) = input else {
            return Err(execution("WASM plugin requires the final G-code hook"));
        };
        if gcode.len() > MAX_GCODE_BYTES {
            return Err(execution("WASM plugin input exceeds the G-code size limit"));
        }
        let options = self.keys.encode(options)?;
        let mut guest = self.module.instantiate()?;
        let args_len = self.arguments.len() + options.len();
        let total = gcode.len() + args_len;
        let ptr = guest.alloc(total as u32)? as usize;
        bounded_range(ptr, total, guest.memory_size())
            .ok_or_else(|| execution("WASM plugin allocation range is out of bounds"))?;
        let options_ptr = ptr + gcode.len();
        guest.write(ptr, gcode);
        guest.write(options_ptr, &self.arguments);
        guest.write(options_ptr + self.arguments.len(), &options);
        let result = guest.process((
            ptr as u32,
            gcode.len() as u32,
            options_ptr as u32,
            args_len as u32,
        ))?;
        if result == u64::MAX {
            return Ok(HookEdit::Unchanged);
        }
        let len = result as u32 as usize;
        if len > MAX_GCODE_BYTES {
            return Err(execution(
                "WASM plugin replacement exceeds the G-code size limit",
            ));
        }
        let ptr = (result >> 32) as usize;
        let range = bounded_range(ptr, len, guest.memory_size())
            .ok_or_else(|| execution("WASM plugin replacement range is out of bounds"))?;
        Ok(HookEdit::ReplaceGCode(guest.read(range)))
    }
}

fn bounded_range(start: usize, len: usize, limit: usize) -> Option<Range<usize>> {
    start
        .checked_add(len)
        .filter(|&end| end <= limit)
        .map(|end| start..end)
}

fn guest_trap(status: i64) -> PluginError {
    execution(match status {
        EXHAUSTED => "WASM plugin fuel exhausted",
        DEPTH_EXHAUSTED => "WASM plugin call depth limit exceeded",
        _ => "WASM plugin trapped",
    })
}

fn execution(message: &str) -> PluginError {
    PluginError::Execution(message.into())
}
