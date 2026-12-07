use clap::{ArgAction, ArgMatches, Command, CommandFactory};

use super::{Cli, DirectSliceArgs};

const SETTINGS: &str = "uptodate_settings";
const FILAMENTS: &str = "uptodate_filaments";
const TARGETS: &str = "downward_settings";

pub(super) fn command() -> Command {
    // Config.cpp:1864–1894 appends entries in argv order. Only change top-level flags.
    [SETTINGS, FILAMENTS, TARGETS]
        .into_iter()
        .fold(Cli::command(), |command, id| {
            command.mut_arg(id, |arg| arg.action(ArgAction::Append).value_delimiter(';'))
        })
}

pub(super) fn resolve(args: &mut DirectSliceArgs, matches: &ArgMatches) {
    // The shared refresh and downward readers still take one semicolon list.
    let list = |id| {
        matches
            .get_many::<String>(id)
            .map(|entries| entries.map(String::as_str).collect::<Vec<_>>().join(";"))
    };
    args.uptodate_settings = list(SETTINGS);
    args.uptodate_filaments = list(FILAMENTS);
    args.project_actions.downward_settings = list(TARGETS);
}
