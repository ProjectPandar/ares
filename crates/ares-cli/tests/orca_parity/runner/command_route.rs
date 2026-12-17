use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) fn native_oracle(bin: &Path) -> bool {
    let declared = std::env::var_os("ARES_ORCA_BIN")
        .map(PathBuf::from)
        .or_else(|| {
            let script = super::super::repo_root().join("scripts/orca-parity.sh");
            script.exists().then_some(script)
        })
        .and_then(|path| fs::canonicalize(path).ok());
    let Some(declared) = declared else {
        return false;
    };
    fs::canonicalize(bin).ok().as_deref() == Some(declared.as_path())
}
