use std::path::Path;

// OrcaSlicer.cpp:8237–8241,1329–1333: setup returns before report handling.
pub(super) fn ensure(datadir: Option<&Path>) {
    if let Some(datadir) = datadir
        && !datadir.as_os_str().is_empty()
        && !datadir.exists()
        && std::fs::create_dir_all(datadir).is_err()
    {
        eprintln!(
            "Could not create data directory: {}\nsetup params error",
            datadir.display()
        );
        std::process::exit(-2);
    }
}
