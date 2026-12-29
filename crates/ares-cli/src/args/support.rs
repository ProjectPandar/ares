use std::path::PathBuf;

use clap::builder::{OsStringValueParser, TypedValueParser};

pub(super) fn no_action_exit() -> ! {
    eprintln!("Neither DISPLAY nor a Wayland socket found, GUI mode not available.\n");
    super::print_help();
    std::process::exit(1);
}

pub(crate) fn path_parser() -> clap::builder::ValueParser {
    OsStringValueParser::new().map(PathBuf::from).into()
}
