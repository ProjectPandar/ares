use std::path::PathBuf;

use clap::builder::{OsStringValueParser, TypedValueParser};

#[cfg(unix)]
fn wayland_socket_available() -> bool {
    if let Ok(socket) = std::env::var("WAYLAND_SOCKET") {
        let valid = socket
            .parse::<i32>()
            .ok()
            .filter(|fd| *fd >= 0)
            .is_some_and(|fd| {
                PathBuf::from("/proc/self/fd").join(fd.to_string()).exists()
                    || PathBuf::from("/dev/fd").join(fd.to_string()).exists()
            });
        return valid;
    }
    let name = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".to_owned());
    if name.is_empty() {
        return false;
    }
    if name.starts_with('/') {
        return PathBuf::from(&name).exists();
    }
    std::env::var("XDG_RUNTIME_DIR")
        .ok()
        .filter(|dir| dir.starts_with('/'))
        .is_some_and(|dir| PathBuf::from(dir).join(name).exists())
}

#[cfg(not(unix))]
fn wayland_socket_available() -> bool {
    false
}

pub(crate) fn display_available() -> bool {
    std::env::var("DISPLAY").is_ok_and(|value| !value.is_empty()) || wayland_socket_available()
}

pub(super) fn no_action_exit() -> ! {
    eprintln!("Neither DISPLAY nor a Wayland socket found, GUI mode not available.\n");
    super::print_help();
    std::process::exit(1);
}

pub(crate) fn path_parser() -> clap::builder::ValueParser {
    OsStringValueParser::new().map(PathBuf::from).into()
}
