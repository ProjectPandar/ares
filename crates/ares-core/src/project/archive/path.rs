use crate::SliceError;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct PackagePath(Box<str>);

impl PackagePath {
    pub(crate) fn root() -> Self {
        Self("".into())
    }

    /// Literal lookup/target path: strip one leading `/`, keep every other
    /// byte as raw text (`bbs_3mf.cpp:2533-2545`, `5153-5159`).
    pub(crate) fn entry(raw: &[u8]) -> Result<Self, SliceError> {
        let raw = raw.strip_prefix(b"/").unwrap_or(raw);
        Self::from_raw(raw)
    }

    /// `mz_zip_archive_file_stat` name: at most 511 bytes, NUL-terminated,
    /// with `\` replaced by `/` as in the 3MF entry loop (`bbs_3mf.cpp:2002-2003`).
    pub(super) fn member_stat(raw: &[u8]) -> Result<Self, SliceError> {
        let raw = &raw[..raw.len().min(511)];
        let raw = raw.split(|&byte| byte == 0).next().unwrap_or_default();
        let normalized: Vec<u8> = raw
            .iter()
            .map(|&byte| if byte == b'\\' { b'/' } else { byte })
            .collect();
        Self::from_raw(&normalized)
    }

    fn from_raw(raw: &[u8]) -> Result<Self, SliceError> {
        Ok(Self(
            String::from_utf8_lossy(raw).into_owned().into_boxed_str(),
        ))
    }

    pub(crate) fn resolve(&self, target: &str) -> Result<Self, SliceError> {
        Self::entry(target.as_bytes())
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}
