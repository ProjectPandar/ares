//! Saved-project root metadata survives sliced export in model metadata order.
use std::path::Path;

use super::super::OrcaRunner;
use super::plain_multi_support::{export, saved_base, zip_members, zip_write};

#[test]
fn saved_sliced_export_preserves_root_metadata_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let mut members = zip_members(&saved_base(&runner, root));
    for (name, bytes) in &mut members {
        if name == "3D/3dmodel.model" {
            let text = String::from_utf8(bytes.clone()).unwrap();
            let metadata = concat!(
                r#" <metadata name="Title">A &amp; B &lt;C&gt; &quot;D&quot;</metadata>"#,
                "\n",
                r#" <metadata name="Designer">Designer &amp; Co</metadata>"#,
                "\n",
                r#" <metadata name="Description">Line &lt;one&gt; &amp; two</metadata>"#,
                "\n",
                r#" <metadata name="License">CC-BY &amp; 4.0</metadata>"#,
                "\n",
                r#" <metadata name="CreationDate">2024-01-02T03:04:05Z</metadata>"#,
                "\n",
            );
            *bytes = text
                .replacen("<resources>", &format!("{metadata}<resources>"), 1)
                .into_bytes();
        }
    }
    let saved = zip_write(&members);
    let files: &[(&str, &[u8])] = &[("saved.3mf", &saved)];
    for selector in ["1", "0"] {
        let base = root.join(format!("saved-metadata-{selector}"));
        let argv = [
            "--slice",
            selector,
            "--outputdir",
            ".",
            "--export-3mf",
            "out.3mf",
            "saved.3mf",
        ];
        let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
        assert!(
            native.status.success(),
            "{}",
            String::from_utf8_lossy(&native.stderr)
        );
        let (ares, ares_dir) = export(
            &base,
            "ares",
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &argv,
            files,
        );
        assert_eq!(
            ares.status.code(),
            Some(0),
            "Ares selector {selector}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        let native_model = super::super::archive_members(&native_dir.join("out.3mf"))
            .into_iter()
            .find(|(name, _)| name == "3D/3dmodel.model")
            .unwrap()
            .1;
        let ares_model = super::super::archive_members(&ares_dir.join("out.3mf"))
            .into_iter()
            .find(|(name, _)| name == "3D/3dmodel.model")
            .unwrap()
            .1;
        assert_eq!(
            String::from_utf8_lossy(&ares_model),
            String::from_utf8_lossy(&native_model),
            "3D/3dmodel.model metadata differs for selector {selector}"
        );
    }
}
