use clap::{Arg, ArgAction, ArgMatches, Command, CommandFactory};

use super::{Cli, DirectSliceArgs};

const SETTINGS: &str = "uptodate_settings";
const FILAMENTS: &str = "uptodate_filaments";
const TARGETS: &str = "downward_settings";

pub(super) fn command() -> Command {
    // Config.cpp:1864–1894 appends entries in argv order. Only change top-level flags.
    let command = [SETTINGS, FILAMENTS, TARGETS]
        .into_iter()
        .fold(Cli::command(), |command, id| {
            command.mut_arg(id, |arg| arg.action(ArgAction::Append).value_delimiter(';'))
        });
    // The top-level help flag is replaced by DirectSliceArgs::help, whose disable is a
    // clap global setting; put the standard help flag back on the subcommands.
    ["slice", "ares-slice-session"]
        .into_iter()
        .fold(command, |command, name| {
            command.mut_subcommand(name, |subcommand| {
                subcommand.arg(
                    Arg::new("help")
                        .short('h')
                        .long("help")
                        .action(ArgAction::Help)
                        .help("Print help"),
                )
            })
        })
}

pub(super) fn resolve(args: &mut DirectSliceArgs, matches: &ArgMatches) {
    super::strings::decode_list_operands(&mut args.load_settings, "load-settings");
    super::strings::decode_list_operands(&mut args.load_filaments, "load-filaments");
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
