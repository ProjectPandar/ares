//! Native and browser adapters for hosted slicing hooks.

mod admission;
mod declaration;
mod javascript;
mod metering;
#[cfg(not(target_arch = "wasm32"))]
mod native_attachment;
mod options;
mod perimeters;
#[cfg(target_arch = "wasm32")]
#[path = "browser.rs"]
mod runtime;
#[cfg(not(target_arch = "wasm32"))]
#[path = "native.rs"]
mod runtime;

pub use declaration::MAX_DECLARATION_BYTES;
pub use javascript::{
    JS_RUNNER_FILE, MAX_JS_SOURCE_BYTES, MAX_RUNNER_BYTES, load_js_gcode_plugin, load_js_plugin,
    validate_js_declaration,
};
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
const PERIMETERS: &str = "ares_perimeters_v1";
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
    load(
        wasm,
        declaration,
        admission::Profile::Guest,
        Vec::new(),
        Entry::GCode,
    )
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

#[derive(Clone, Copy, Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
enum Entry {
    #[default]
    #[serde(rename = "gcodePostProcess")]
    GCode,
    Perimeters,
}

impl Entry {
    const fn export(self) -> &'static str {
        match self {
            Self::GCode => POST_PROCESS,
            Self::Perimeters => PERIMETERS,
        }
    }

    const fn step(self) -> SlicingPipelineStep {
        match self {
            Self::GCode => SlicingPipelineStep::GCodePostProcess,
            Self::Perimeters => SlicingPipelineStep::Perimeters,
        }
    }
}

fn load(
    wasm: &[u8],
    declaration: PluginDeclaration,
    profile: admission::Profile,
    arguments: Vec<u8>,
    entry: Entry,
) -> Result<PluginCapability, LoadError> {
    declaration.validate()?;
    let wasm = metering::instrument(wasm, profile, entry)?;
    let module = GuestModule::compile(&wasm)?;
    let keys = OptionKeys::from_declarations(&declaration.options);
    Ok(PluginCapability {
        reference: declaration.reference,
        version: declaration.version,
        options: declaration.options,
        steps: vec![entry.step()],
        hook: Box::new(HostedHook {
            module,
            keys,
            arguments,
            entry,
        }),
    })
}

struct HostedHook {
    module: GuestModule,
    keys: OptionKeys,
    arguments: Vec<u8>,
    entry: Entry,
}

impl SlicingPipelineHook for HostedHook {
    fn run(
        &mut self,
        input: HookInput<'_>,
        options: &PluginOptions,
    ) -> Result<HookEdit, PluginError> {
        match (self.entry, input) {
            (Entry::GCode, HookInput::GCodePostProcess(gcode)) => self
                .call(gcode, options, MAX_GCODE_BYTES)
                .map(|bytes| bytes.map_or(HookEdit::Unchanged, HookEdit::ReplaceGCode)),
            (Entry::Perimeters, HookInput::Perimeters(input)) => {
                let encoded = perimeters::encode(input)?;
                match self.call(&encoded, options, perimeters::MAX_JSON_BYTES)? {
                    Some(bytes) => perimeters::decode(&bytes),
                    None => Ok(HookEdit::Unchanged),
                }
            }
            (Entry::GCode, _) => Err(execution("WASM plugin requires the final G-code hook")),
            (Entry::Perimeters, _) => Err(execution("JavaScript plugin requires typed perimeters")),
        }
    }
}

impl HostedHook {
    fn call(
        &self,
        input: &[u8],
        options: &PluginOptions,
        limit: usize,
    ) -> Result<Option<Vec<u8>>, PluginError> {
        if input.len() > limit {
            return Err(execution(match self.entry {
                Entry::GCode => "WASM plugin input exceeds the G-code size limit",
                Entry::Perimeters => "JavaScript perimeter input exceeds the size limit",
            }));
        }
        let options = self.keys.encode(options)?;
        let mut guest = self.module.instantiate(self.entry.export())?;
        let args_len = self.arguments.len() + options.len();
        let total = input.len() + args_len;
        let ptr = guest.alloc(total as u32)? as usize;
        bounded_range(ptr, total, guest.memory_size())
            .ok_or_else(|| execution("WASM plugin allocation range is out of bounds"))?;
        let options_ptr = ptr + input.len();
        guest.write(ptr, input);
        guest.write(options_ptr, &self.arguments);
        guest.write(options_ptr + self.arguments.len(), &options);
        let result = guest.process((
            ptr as u32,
            input.len() as u32,
            options_ptr as u32,
            args_len as u32,
        ))?;
        if result == u64::MAX {
            return Ok(None);
        }
        let len = result as u32 as usize;
        if len > limit {
            return Err(execution(match self.entry {
                Entry::GCode => "WASM plugin replacement exceeds the G-code size limit",
                Entry::Perimeters => "JavaScript perimeter edits exceed the size limit",
            }));
        }
        let ptr = (result >> 32) as usize;
        let range = bounded_range(ptr, len, guest.memory_size())
            .ok_or_else(|| execution("WASM plugin replacement range is out of bounds"))?;
        Ok(Some(guest.read(range)))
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
