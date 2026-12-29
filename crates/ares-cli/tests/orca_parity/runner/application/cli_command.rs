use std::{
    ffi::OsStr,
    io,
    process::{Command, Output},
};

pub(crate) struct CliCommand(pub(super) Command);

pub(crate) fn cli_command() -> CliCommand {
    CliCommand::new(env!("CARGO_BIN_EXE_ares"))
}

impl CliCommand {
    pub(crate) fn new(binary: impl AsRef<OsStr>) -> Self {
        Self(Command::new(binary))
    }

    pub(crate) fn arg(&mut self, arg: impl AsRef<OsStr>) -> &mut Self {
        self.0.arg(arg);
        self
    }

    pub(crate) fn args<I, S>(&mut self, args: I) -> &mut Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.0.args(args);
        self
    }

    pub(crate) fn output(&mut self) -> io::Result<Output> {
        let given = |flags: &[&str]| {
            self.0
                .get_args()
                .filter_map(OsStr::to_str)
                .map(|arg| arg.split_once('=').map_or(arg, |(flag, _)| flag))
                .any(|flag| flags.contains(&flag))
        };
        let explicit = given(&[
            "--project-preset-catalog",
            "--load-settings",
            "--load-filaments",
            "--resources-dir",
            "--uptodate",
        ]);
        let folder = !given(&["--project-preset-catalog", "--datadir"])
            && self.0.get_args().next().is_some_and(|arg| arg == "slice");
        if (!explicit || folder)
            && let Some(supply) = super::project_presets::project_supply()
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error.to_string()))?
        {
            if explicit {
                // `native_arguments` starts the original with the same data folder.
                self.0.arg("--datadir").arg(&supply.native_dir);
            } else {
                self.0
                    .arg("--project-preset-catalog")
                    .arg(&supply.catalog_path);
            }
        }
        self.0.output()
    }
}
