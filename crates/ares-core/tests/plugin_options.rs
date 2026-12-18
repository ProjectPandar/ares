use crate::plugin_project;

use std::{cell::Cell, rc::Rc};

use ares_core::{
    ConfigOverrides, DirectProjectSliceRequest, GenerationMetadata, SliceError, SlicerContext,
    plugin::{
        CapabilityReference, HookEdit, HookInput, PluginCapability, PluginError, PluginOption,
        PluginOptionKind, PluginOptionScope, PluginOptions, PluginSliceSession,
        SlicingPipelineHook, SlicingPipelineStep,
    },
    slice_project_plate, slice_project_plate_to_sink,
};
use serde_json::{Value, json};

use PluginOptionScope::{Filament, Print, Printer};

const VERSION: &str = "1.2.3";
const PRINT_KEY: &str = "print_plugin_config_overrides";
const PRINTER_KEY: &str = "printer_plugin_config_overrides";
const FILAMENT_KEY: &str = "filament_plugin_config_overrides";

struct OptionsComment {
    calls: Rc<Cell<usize>>,
}

impl SlicingPipelineHook for OptionsComment {
    fn run(
        &mut self,
        input: HookInput<'_>,
        options: &PluginOptions,
    ) -> Result<HookEdit, PluginError> {
        let HookInput::GCodePostProcess(gcode) = input else {
            panic!("expected final G-code");
        };
        self.calls.set(self.calls.get() + 1);
        let mut output = gcode.to_vec();
        output.extend_from_slice(
            format!(
                "\n; plugin modes: {:?} / {:?} / {:?}; extra: {:?}\n",
                options.get(Print, "mode"),
                options.get(Printer, "mode"),
                options.get(Filament, "mode"),
                options.get(Print, "not-declared"),
            )
            .as_bytes(),
        );
        Ok(HookEdit::ReplaceGCode(output))
    }
}

fn session(scopes: &[PluginOptionScope], calls: &Rc<Cell<usize>>) -> PluginSliceSession {
    PluginSliceSession::new(vec![PluginCapability {
        reference: CapabilityReference {
            name: plugin_project::NAME.to_owned(),
            uuid: plugin_project::UUID.to_owned(),
            capability: plugin_project::CAPABILITY.to_owned(),
        },
        version: VERSION.to_owned(),
        options: scopes
            .iter()
            .map(|&scope| PluginOption {
                key: "mode".to_owned(),
                scope,
                label: "Mode".to_owned(),
                tooltip: "Select the hook output mode".to_owned(),
                kind: match scope {
                    Print => PluginOptionKind::Integer {
                        default: 2,
                        range: Some(1..=8),
                    },
                    Printer => PluginOptionKind::Enum {
                        default: "quiet".to_owned(),
                        choices: vec!["quiet".to_owned(), "fast".to_owned()],
                    },
                    Filament => PluginOptionKind::Boolean { default: false },
                },
            })
            .collect(),
        steps: vec![SlicingPipelineStep::GCodePostProcess],
        hook: Box::new(OptionsComment {
            calls: Rc::clone(calls),
        }),
    }])
}

fn entry(config: Value) -> Value {
    json!({
        "plugin_key": plugin_project::UUID,
        "capability": plugin_project::CAPABILITY,
        "capability_type": "slicing-pipeline",
        "plugin_version": VERSION,
        "cap_config": config,
    })
}

fn project(selected: bool, edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    plugin_project::cube_with_settings(|settings| {
        let capability = plugin_project::CAPABILITY;
        settings["slicing_pipeline_plugin"] = if selected {
            json!([capability])
        } else {
            json!([])
        };
        let (name, uuid) = (plugin_project::NAME, plugin_project::UUID);
        settings["plugins"] = json!([format!("{name};{uuid};{capability}")]);
        edit(settings);
    })
}

async fn slice(project: &[u8], context: SlicerContext<'_>) -> Vec<u8> {
    slice_project_plate(
        project,
        GenerationMetadata::default(),
        None,
        &ConfigOverrides::default(),
        context,
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn final_hook_uses_scoped_options_for_the_current_slice() {
    let calls = Rc::new(Cell::new(0));
    let mut session = session(&[Print, Printer, Filament], &calls);
    let mut other_plugin = entry(json!({"mode": "wrong type"}));
    other_plugin["plugin_key"] = json!(plugin_project::NAME);
    let mut other_capability = entry(json!({"mode": "wrong type"}));
    other_capability["capability"] = json!("another-capability");
    let mut other_type = entry(json!({"mode": "wrong type"}));
    other_type["capability_type"] = json!("importer");
    let mut stale = entry(json!({"mode": "wrong type"}));
    stale["plugin_version"] = json!("1.0.0");

    let configured = project(true, |settings| {
        let print = json!([
            entry(json!({"mode": 4})),
            entry(json!({"mode": 7, "not-declared": "opaque"})),
            other_plugin,
            other_capability,
            other_type,
        ]);
        settings[PRINT_KEY] = json!(print.to_string());
        settings[PRINTER_KEY] = json!(json!([entry(json!({"mode": "fast"}))]).to_string());
        settings[FILAMENT_KEY] = json!(json!([entry(json!({"mode": true}))]).to_string());
    });
    let output = slice(
        &configured,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;
    assert!(output.ends_with(b"; plugin modes: Some(Integer(7)) / Some(Text(\"fast\")) / Some(Boolean(true)); extra: None\n"));

    let updated = project(true, |settings| {
        settings[PRINT_KEY] = json!(json!([stale]).to_string());
        settings[PRINTER_KEY] = json!(json!([entry(json!({"mode": "quiet"}))]).to_string());
        settings[FILAMENT_KEY] = json!("[]");
    });
    let output = slice(
        &updated,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;
    assert!(output.ends_with(b"; plugin modes: Some(Integer(2)) / Some(Text(\"quiet\")) / Some(Boolean(false)); extra: None\n"));
    assert_eq!(calls.get(), 2);
}

#[tokio::test]
async fn final_hook_does_not_resolve_undeclared_scopes() {
    let calls = Rc::new(Cell::new(0));
    let mut session = session(&[Print], &calls);
    let configured = project(true, |settings| {
        settings[PRINT_KEY] = json!("");
        settings[PRINTER_KEY] = json!("not a JSON array");
        settings[FILAMENT_KEY] = json!(json!([entry(json!({"mode": true}))]).to_string());
    });
    let output = slice(
        &configured,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;
    assert!(output.ends_with(b"; plugin modes: Some(Integer(2)) / None / None; extra: None\n"));
    assert_eq!(calls.get(), 1);
}

#[tokio::test]
async fn invalid_options_only_prevent_export_for_an_active_hook() {
    let calls = Rc::new(Cell::new(0));
    let mut session = session(&[Print], &calls);
    let make_project =
        |selected, raw: &str| project(selected, |settings| settings[PRINT_KEY] = json!(raw));
    for (invalid, option_key) in [
        ("not JSON".to_owned(), None),
        ("{}".to_owned(), None),
        (json!([entry(json!(false))]).to_string(), None),
        (
            json!([entry(json!({"mode": "7"}))]).to_string(),
            Some("mode"),
        ),
        (json!([entry(json!({"mode": 9}))]).to_string(), Some("mode")),
    ] {
        let mut sink = Vec::new();
        let failure = slice_project_plate_to_sink(
            make_project(true, &invalid),
            DirectProjectSliceRequest {
                plate: None,
                overrides: &ConfigOverrides::default(),
                system_catalog: None,
            },
            GenerationMetadata::default(),
            SlicerContext::new(0).with_plugin_session(&mut session),
            &mut sink,
        )
        .await;
        let Err(SliceError::InvalidInput(message)) = failure else {
            panic!("expected invalid plugin configuration for {invalid}");
        };
        assert!(message.contains(PRINT_KEY), "{message}");
        if let Some(key) = option_key {
            assert!(message.contains(plugin_project::CAPABILITY), "{message}");
            assert!(message.contains(key), "{message}");
        }
        assert!(sink.is_empty());
    }
    let raw = "not JSON";
    let unattached = slice(&make_project(true, raw), SlicerContext::new(0)).await;
    assert!(!unattached.is_empty());
    let cleared = make_project(false, raw);
    let attached = slice(
        &cleared,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;
    assert_eq!(attached, slice(&cleared, SlicerContext::new(0)).await);
    assert_eq!(calls.get(), 0);

    let valid = plugin_project::cube_with_selection(true);
    let recovered = slice(
        &valid,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;
    assert!(recovered.ends_with(b"; plugin modes: Some(Integer(2)) / None / None; extra: None\n"));
    assert_eq!(calls.get(), 1);
}
