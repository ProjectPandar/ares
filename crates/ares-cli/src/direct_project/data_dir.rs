use std::path::Path;

pub(super) fn ensure(datadir: Option<&Path>) {
    if let Some(datadir) = datadir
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
