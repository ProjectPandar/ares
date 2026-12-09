//! A print-scoped option and a final G-code hook using the public Rust API.

use ares_core::plugin::{
    CapabilityReference, HookEdit, HookInput, PluginCapability, PluginError, PluginOption,
    PluginOptionKind, PluginOptionScope, PluginOptionValue, PluginOptions, SlicingPipelineHook,
    SlicingPipelineStep,
};

const TAG: &str = "tag";

/// Creates the capability selected by the project's ares-rust-starter entry.
#[must_use]
pub fn capability() -> PluginCapability {
    PluginCapability {
        reference: CapabilityReference {
            name: "Ares Rust Starter".to_owned(),
            uuid: "25d3a2e0-84b9-4f9e-b447-dc3602adeec1".to_owned(),
            capability: "ares-rust-starter".to_owned(),
        },
        version: "0.0.0".to_owned(),
        options: vec![PluginOption {
            key: TAG.to_owned(),
            scope: PluginOptionScope::Print,
            label: "Tag".to_owned(),
            tooltip: "Number appended to the export as a comment".to_owned(),
            kind: PluginOptionKind::Integer {
                default: 1,
                range: Some(1..=9),
            },
        }],
        steps: vec![SlicingPipelineStep::GCodePostProcess],
        hook: Box::new(AppendTag),
    }
}

struct AppendTag;

impl SlicingPipelineHook for AppendTag {
    fn run(
        &mut self,
        input: HookInput<'_>,
        options: &PluginOptions,
    ) -> Result<HookEdit, PluginError> {
        let HookInput::GCodePostProcess(gcode) = input else {
            return Err(PluginError::InvalidEdit(
                "the starter requires final G-code",
            ));
        };
        let Some(PluginOptionValue::Integer(tag)) = options.get(PluginOptionScope::Print, TAG)
        else {
            return Err(PluginError::Execution(
                "missing resolved print tag".to_owned(),
            ));
        };

        let mut edited = gcode.to_vec();
        if !edited.is_empty() && !edited.ends_with(b"\n") {
            edited.push(b'\n');
        }
        edited.extend_from_slice(format!("; ares-rust-starter tag={tag}\n").as_bytes());
        Ok(HookEdit::ReplaceGCode(edited))
    }
}
