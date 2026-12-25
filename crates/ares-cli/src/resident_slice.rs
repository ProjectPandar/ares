use std::{
    error::Error,
    fs,
    io::{self, BufRead as _},
    path::PathBuf,
    sync::Arc,
};

use ares_core::{
    CliPresetProject, ConfigOverrides, GCodeSink as _, ResidentProjectOutput, ResidentProjectSlice,
};
use ares_plugin_host::{AcceptedGCodeRevision, MAX_GCODE_BYTES, WatchedGCodeAttachment};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::{failure::CliFailure, gcode_file_sink::AtomicFileSink};

/// Open a resident single-plate 3MF session using JSON Lines on stdin and stdout.
#[derive(clap::Args)]
pub(crate) struct Args {
    #[arg(value_name = "PROJECT.3mf")]
    input: PathBuf,
    /// One-based plate number (first by default).
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
    plate: Option<u32>,
    /// Original-machine and retained preset resource root.
    #[arg(long)]
    resources_dir: Option<PathBuf>,
    /// Initial binary WASM final G-code attachment.
    #[arg(
        long = "ares-wasm-plugin",
        requires = "declaration",
        value_name = "WASM"
    )]
    wasm: Option<PathBuf>,
    /// Initial JSON declaration for the attachment.
    #[arg(
        long = "ares-plugin-declaration",
        requires = "wasm",
        value_name = "JSON"
    )]
    declaration: Option<PathBuf>,
}

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "kebab-case")]
enum Request {
    Configure {
        wasm: PathBuf,
        declaration: PathBuf,
    },
    Detach,
    Slice {
        output: PathBuf,
        #[serde(default)]
        overrides: Map<String, Value>,
    },
    Close,
}

struct Session {
    project: ResidentProjectSlice,
    watched: Option<WatchedGCodeAttachment>,
    accepted: Option<AcceptedGCodeRevision>,
}

pub(super) async fn run(args: Args) -> Result<(), CliFailure> {
    let mut admission =
        crate::first_3mf::admit(std::slice::from_ref(&args.input), false, true, None)?
            .check_mixed_slots(None)?;
    let mut session = Session::open(args, &mut admission)?;
    let mut events = io::stdout().lock();
    send(&mut events, json!({"event": "ready"}))?;
    for line in io::stdin().lock().lines() {
        let request = serde_json::from_str(&line?);
        let response = match request {
            Ok(request) => session.handle(request, &mut events).await,
            Err(error) => Err(error.into()),
        };
        match response {
            Ok(Some(event)) => send(&mut events, event)?,
            Ok(None) => {
                send(&mut events, json!({"event": "closed"}))?;
                break;
            }
            Err(error) => send(
                &mut events,
                json!({
                    "event": "error", "message": error.to_string(), "pluginRevision": session.revision(),
                }),
            )?,
        }
    }
    Ok(())
}

impl Session {
    fn open(args: Args, admission: &mut crate::first_3mf::Admission) -> Result<Self, CliFailure> {
        if crate::input_extension(&args.input).as_deref() != Some("3mf") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "resident slices require 3MF project input",
            )
            .into());
        }
        let (preloaded_bytes, preloaded_project) = admission.take_with_bytes();
        let input = match preloaded_bytes {
            Some(bytes) => bytes,
            None => Arc::new(fs::read(&args.input)?),
        };
        let filename = args.input.to_string_lossy().into_owned();
        let admitted = match preloaded_project {
            Some(project) => project,
            None => CliPresetProject::open(Arc::clone(&input), false, &filename)
                .map_err(io::Error::other)?,
        };
        let resources = crate::installed_resources::resolve(args.resources_dir.as_deref())?;
        let machine = crate::compatible_machine::read_machine_full(
            admitted.upward_source().map_err(io::Error::other)?,
            &resources,
        )?;
        let catalog = crate::project_presets::retained_printer_catalog(
            &resources,
            None,
            admitted.upward_source().map_err(io::Error::other)?,
            args.resources_dir.is_some(),
        )?;
        let watched = args
            .wasm
            .zip(args.declaration)
            .map(|(wasm, declaration)| WatchedGCodeAttachment::new(wasm, declaration))
            .transpose()?;
        Ok(Self {
            project: ResidentProjectSlice::new_saved_cli(
                input,
                args.plate,
                catalog,
                machine,
                MAX_GCODE_BYTES,
            )
            .with_preloaded_cli(admitted, filename),
            watched,
            accepted: None,
        })
    }

    fn revision(&self) -> Option<&str> {
        self.accepted.as_ref().map(AcceptedGCodeRevision::as_str)
    }

    async fn handle(
        &mut self,
        request: Request,
        events: &mut impl io::Write,
    ) -> Result<Option<Value>, Box<dyn Error>> {
        let event = match request {
            Request::Configure { wasm, declaration } => {
                self.watched = Some(WatchedGCodeAttachment::new(wasm, declaration)?);
                json!({"event": "configured", "pluginRevision": self.revision()})
            }
            Request::Detach => {
                self.project.replace_final_hook(None)?;
                self.watched = None;
                self.accepted = None;
                json!({"event": "detached", "pluginRevision": null})
            }
            Request::Slice { output, overrides } => self.slice(output, overrides, events).await?,
            Request::Close => return Ok(None),
        };
        Ok(Some(event))
    }

    async fn slice(
        &mut self,
        destination: PathBuf,
        overrides: Map<String, Value>,
        events: &mut impl io::Write,
    ) -> Result<Value, Box<dyn Error>> {
        if let Some(watched) = &self.watched
            && let Some((revision, capability)) = watched.capture(self.accepted.as_ref())?
        {
            self.project.replace_final_hook(Some(capability))?;
            self.accepted = Some(revision);
        }
        let revision = self.revision().map(str::to_owned);
        send(
            events,
            json!({"event": "slice-started", "pluginRevision": revision}),
        )?;
        let overrides = ConfigOverrides::from_json(&serde_json::to_vec(&overrides)?)?;
        let reused = self
            .project
            .slice_and_publish(overrides, |slice| publish(destination, slice))
            .await?;
        Ok(json!({
            "event": "sliced", "pluginRevision": revision,
            "pristineExport": if reused { "reused" } else { "built" },
        }))
    }
}

fn publish(destination: PathBuf, slice: ResidentProjectOutput) -> Result<bool, Box<dyn Error>> {
    let mut sink = AtomicFileSink::new(destination);
    for chunk in slice
        .output
        .gcode
        .chunks(ares_core::GCODE_OUTPUT_BLOCK_SIZE)
    {
        if let Err(error) = sink.write_chunk(chunk) {
            return Err(sink.take_error().map_or_else(|| error.into(), Into::into));
        }
    }
    sink.commit()?;
    Ok(slice.reused_export)
}

fn send(events: &mut impl io::Write, event: Value) -> io::Result<()> {
    writeln!(events, "{event}")?;
    events.flush()
}
