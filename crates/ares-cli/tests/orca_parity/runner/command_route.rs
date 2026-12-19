use std::path::Path;

pub(super) fn native_oracle(bin: &Path) -> bool {
    super::super::native_command::is_native(bin)
}
