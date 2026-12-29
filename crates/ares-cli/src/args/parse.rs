use clap::{FromArgMatches, parser::ValueSource};
use std::ffi::OsString;

use super::{
    ActionOrder, Cli, Commands, parse_errors, preset_lists, print_options, saved_transform,
    support, words,
};

pub(crate) fn parse() -> Cli {
    let command = print_options::command();
    let raw: Vec<OsString> = std::env::args_os().collect();
    let words::Normalized { argv, error } = words::normalize(&command, &raw);
    if let Some(error) = error {
        if let Err(clap_error) = command.clone().try_get_matches_from(&argv)
            && parse_errors::is_value_error(&clap_error)
        {
            parse_errors::exit(clap_error);
        }
        match error {
            words::WordError::Unknown(token) => parse_errors::report_unknown_option(&token),
            words::WordError::MissingValue(token) => parse_errors::report_missing_value(&token),
        }
    }
    if argv.len() == 1 {
        support::no_action_exit();
    }
    let actions = ActionOrder::from_argv(&command, &argv);
    let matches = command_matches(command, &argv);
    let mut cli = Cli::from_arg_matches(&matches).unwrap_or_else(|error| error.exit());
    // OrcaSlicer.cpp:8221-8226 collects actions and transforms by presence, so
    // `--info=false` still prints the model information.
    let given = |id| matches.value_source(id) == Some(ValueSource::CommandLine);
    cli.direct.help = given("help");
    cli.direct.info = given("info");
    cli.direct.export_stl = given("export_stl");
    cli.direct.assemble = given("assemble");
    cli.direct.convert_unit = given("convert_unit");
    for values in [
        &mut cli.direct.load_settings,
        &mut cli.direct.load_filaments,
    ]
    .into_iter()
    .flatten()
    {
        *values = values
            .iter()
            .flat_map(|value| crate::split_native_list(value))
            .collect();
    }
    cli.direct.actions = actions;
    for list in [
        &mut cli.direct.load_settings,
        &mut cli.direct.load_filaments,
    ] {
        if list
            .as_deref()
            .is_some_and(|values| values.len() == 1 && values[0].is_empty())
        {
            list.replace(Vec::new());
        }
    }
    for list in [
        &mut cli.direct.metadata_name,
        &mut cli.direct.metadata_value,
    ] {
        if list.len() == 1 && list[0].is_empty() {
            list.clear();
        }
    }
    cli.direct.load_assemble_list = cli
        .direct
        .load_assemble_list
        .filter(|path| !path.as_os_str().is_empty());
    cli.direct.resolve_int_lists();
    // OrcaSlicer.cpp:8216-8217: resolve positional inputs in the invocation cwd
    // before actions, loading, or diagnostics inspect their paths.
    for input in &mut cli.direct.inputs {
        *input = crate::positional_warnings::resolve_input(input);
    }
    if let Some(Commands::Slice(args)) = &mut cli.command {
        args.resolve_int_lists();
        for input in &mut args.inputs {
            *input = crate::positional_warnings::resolve_input(input);
        }
        args.actions = cli.direct.actions.clone();
        // A complete preset catalog stands for the bundle of the data folder.
        if args.project_preset_catalog.is_none() {
            let datadir = args
                .datadir
                .as_deref()
                .filter(|path| !path.as_os_str().is_empty());
            args.print_overrides
                .set_preset_bundle_error(preset_bundle_error(datadir));
        }
    }
    if cli.command.is_none() {
        if let Some(failure) = cli.direct.early_admission_failure() {
            failure.report(
                #[cfg(target_os = "linux")]
                cli.direct.strict_enabled(),
            );
        }
        cli.direct.datadir = cli
            .direct
            .datadir
            .filter(|path| !path.as_os_str().is_empty());
        preset_lists::resolve(&mut cli.direct, &matches);
    }
    cli.direct.print_overrides = print_options::resolve(&cli, &matches);
    let preset_bundle_error = preset_bundle_error(cli.direct.datadir.as_deref());
    cli.direct
        .print_overrides
        .set_preset_bundle_error(preset_bundle_error);
    saved_transform::resolve_route(&mut cli, &matches);
    crate::direct_stl::clone_objects::resolve_route(&cli.direct);
    crate::direct_stl::filament_ids::resolve_route(&cli.direct);
    crate::direct_stl::time_limit::resolve_actions(&mut cli.direct);
    cli
}

fn preset_bundle_error(datadir: Option<&std::path::Path>) -> Option<String> {
    let system = datadir.map_or_else(
        || std::path::PathBuf::from("system"),
        |dir| dir.join("system"),
    );
    let error = std::fs::read_dir(&system).err()?;
    let code = error.raw_os_error().unwrap_or_default();
    let message = error.to_string();
    let description = message.split(" (os error ").next().unwrap_or(&message);
    Some(format!(
        "boost::filesystem::directory_iterator::construct: {description} [system:{code}]: \"{}\"",
        system.display()
    ))
}

fn command_matches(command: clap::Command, argv: &[OsString]) -> clap::ArgMatches {
    match command.try_get_matches_from(argv) {
        Ok(matches) => matches,
        Err(error) => parse_errors::exit(error),
    }
}
