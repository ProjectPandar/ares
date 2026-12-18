use ares_core::{
    ConfigOverrides, GenerationMetadata, ProfileSliceRequest, SliceError, SlicerContext,
};
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::PathBuf, sync::OnceLock};

pub(crate) struct Supply {
    pub(crate) catalog: String,
    pub(crate) native_dir: PathBuf,
    pub(crate) digest: String,
    pub(crate) catalog_path: PathBuf,
}

pub(crate) fn project_supply() -> Result<Option<&'static Supply>, SliceError> {
    static SUPPLY: OnceLock<Result<Option<Supply>, String>> = OnceLock::new();
    SUPPLY
        .get_or_init(read_supply)
        .as_ref()
        .map(Option::as_ref)
        .map_err(|error| SliceError::InvalidInput(error.clone()))
}

fn sha256_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = Sha256::digest(bytes);
    let mut out = [0u8; 64];
    for (i, &byte) in digest.iter().enumerate() {
        out[i * 2] = HEX[(byte >> 4) as usize];
        out[i * 2 + 1] = HEX[(byte & 0x0f) as usize];
    }
    String::from_utf8(out.to_vec()).unwrap()
}

#[cfg(unix)]
fn cached_catalog_digest(meta: &fs::Metadata, bytes: &[u8]) -> String {
    use std::io::Write;
    use std::os::unix::fs::MetadataExt;

    if meta.size() != bytes.len() as u64 {
        return sha256_hex(bytes);
    }
    let cache_dir = std::env::temp_dir().join("ares-catalog-sha256");
    let cache_path = cache_dir.join(format!(
        "{}-{}-{}-{}-{}.sha256",
        meta.dev(),
        meta.ino(),
        meta.size(),
        meta.mtime(),
        meta.mtime_nsec()
    ));
    if let Ok(cached) = fs::read_to_string(&cache_path)
        && cached.len() == 64
        && cached
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return cached;
    }
    let digest = sha256_hex(bytes);
    if fs::create_dir_all(&cache_dir).is_ok()
        && let Ok(mut tmp) = tempfile::NamedTempFile::new_in(&cache_dir)
        && tmp.write_all(digest.as_bytes()).is_ok()
    {
        let tmp_path = tmp.into_temp_path();
        if fs::rename(&tmp_path, &cache_path).is_ok() {
            let _ = tmp_path.keep();
        }
    }
    digest
}

#[cfg(not(unix))]
fn cached_catalog_digest(_meta: &fs::Metadata, bytes: &[u8]) -> String {
    sha256_hex(bytes)
}

fn read_supply() -> Result<Option<Supply>, String> {
    let Some(path) = std::env::var_os("ARES_PARITY_PROJECT_PRESET_CATALOG") else {
        return Ok(None);
    };
    let path = PathBuf::from(path);
    let mut file = fs::File::open(&path)
        .map_err(|error| format!("cannot read supplied catalog {}: {error}", path.display()))?;
    let meta = file
        .metadata()
        .map_err(|error| format!("cannot read supplied catalog {}: {error}", path.display()))?;
    let mut catalog = String::with_capacity(meta.len() as usize);
    file.read_to_string(&mut catalog)
        .map_err(|error| format!("cannot read supplied catalog {}: {error}", path.display()))?;
    let parent = path
        .parent()
        .ok_or_else(|| "catalog has no supply directory".to_owned())?;
    #[derive(serde::Deserialize)]
    struct Receipt {
        catalog_sha256: String,
    }
    let receipt: Receipt = serde_json::from_slice(
        &fs::read(parent.join("source-hashes.json")).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let supply = Supply {
        digest: cached_catalog_digest(&meta, catalog.as_bytes()),
        native_dir: parent.join("native"),
        catalog,
        catalog_path: path,
    };
    if supply.digest != receipt.catalog_sha256 {
        return Err("supplied catalog differs from its runtime producer receipt".to_owned());
    }
    if !supply.native_dir.join("system").is_dir() {
        return Err("supplied catalog has no staged Native system tree".to_owned());
    }
    Ok(Some(supply))
}

pub(crate) fn request<'a>(
    supply: &'a Supply,
    plate: Option<u32>,
    overrides: &'a ConfigOverrides,
) -> ProfileSliceRequest<'a> {
    ProfileSliceRequest {
        filename: "project.3mf",
        catalog_json: &supply.catalog,
        selection_json: r#"{"from_project":true,"uptodate":false}"#,
        plate,
        overrides,
        placement: ares_core::Placement::None,
    }
}

pub(crate) async fn slice_project_plate_validated(
    input: impl AsRef<[u8]>,
    metadata: GenerationMetadata,
    plate: Option<u32>,
    overrides: &ConfigOverrides,
    context: SlicerContext<'_>,
) -> Result<Vec<u8>, SliceError> {
    match project_supply()? {
        None => {
            ares_core::slice_project_plate_validated(input, metadata, plate, overrides, context)
                .await
        }
        Some(supply) => {
            ares_core::slice_with_profiles_validated(
                input,
                request(supply, plate, overrides),
                metadata,
                context,
            )
            .await
        }
    }
}
