use std::{fmt::Write as _, io, io::Cursor, io::Write as _};

use ares_core::{
    CancelToken, ConfigOverrides, PrintWarning, SlicerContext, SlicingNotificationType,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{assert_cancel_before_phase, slice, write_hash};

const NECESSITY: &[u8] =
    include_bytes!("../../../../tests/parity/spiral-vase-admission/two-object-by-object-apart.3mf");
const TREE: &[u8] =
    include_bytes!("../../../ares-cli/tests/organic_merge_affinity/overhang-organic.3mf");
const BELT_TREE: &[u8] =
    include_bytes!("../../../../tests/parity/belt-tree-support/hybrid-cantilever.3mf");

fn support_warning(warnings: &[PrintWarning]) -> Option<&str> {
    warnings
        .iter()
        .find(|warning| warning.message_type == SlicingNotificationType::NeedSupportOn)
        .map(|warning| warning.message.as_str())
}

async fn witness(
    hashes: &mut String,
    label: &str,
    project: &[u8],
    options: &str,
    expected_warning: Option<&str>,
) {
    let options = ConfigOverrides::from_json(options.as_bytes()).unwrap();
    let mut output = Vec::new();
    let warnings = slice(project, &options, SlicerContext::new(0), &mut output)
        .await
        .unwrap_or_else(|error| panic!("{label}: {error}"));
    let gcode = std::str::from_utf8(&output).unwrap();
    assert!(!gcode.is_empty(), "{label}: no G-code");
    let warning = support_warning(&warnings);
    if let Some(expected) = expected_warning {
        assert!(
            warning.is_some_and(|message| message.contains(expected)),
            "{label}: {warnings:?}"
        );
        assert!(
            !gcode.lines().any(|line| line == ";TYPE:Support"),
            "{label}"
        );
    } else {
        assert_eq!(warning, None, "{label}: {warnings:?}");
        assert!(gcode.lines().any(|line| line == ";TYPE:Support"), "{label}");
    }
    write_hash(hashes, label, output);
    write_hash(
        hashes,
        &format!("{label}_warnings"),
        format!("{warnings:?}"),
    );
}

pub(super) async fn append_witness_hashes(hashes: &mut String) {
    for (label, project, options, warning) in [
        (
            "first_pass_support_necessity",
            NECESSITY,
            "{}",
            Some("a floating cantilever"),
        ),
        (
            "organic_auto_support",
            TREE,
            r#"{"support_type":"tree(auto)"}"#,
            None,
        ),
        (
            "hybrid_auto_support",
            TREE,
            r#"{"support_type":"tree(auto)","support_style":"tree_hybrid"}"#,
            None,
        ),
        (
            "belt_hybrid_support",
            BELT_TREE,
            r#"{"belt_support_floor_offset":"1"}"#,
            None,
        ),
    ] {
        witness(hashes, label, project, options, warning).await;
    }
    for (label, islands, expected) in [
        ("cutoff_at_limit", 100, "floating regions"),
        ("cutoff_above_limit", 101, "a floating cantilever"),
    ] {
        witness(
            hashes,
            label,
            &cutoff_project(islands),
            r#"{"enable_support":"0","enforce_support_layers":"0","brim_type":"no_brim"}"#,
            Some(expected),
        )
        .await;
    }
}

#[tokio::test]
async fn canceling_the_support_check_writes_no_gcode_and_preserves_the_next_warnings() {
    let overrides = ConfigOverrides::default();
    let mut original = Vec::new();
    let expected = slice(NECESSITY, &overrides, SlicerContext::new(0), &mut original)
        .await
        .unwrap();
    assert!(support_warning(&expected).is_some());
    assert_cancel_before_phase(NECESSITY, "Checking support necessity", &overrides).await;

    let mut recovered = Vec::new();
    let fresh = SlicerContext::new(0).with_cancel_token(CancelToken::new());
    let warnings = slice(NECESSITY, &overrides, fresh, &mut recovered)
        .await
        .unwrap();
    assert!(
        recovered == original,
        "cancel changed the next slice's bytes"
    );
    assert_eq!(warnings, expected);
}

fn cutoff_project(islands: usize) -> Vec<u8> {
    let mut mesh = Mesh::default();
    // The early ledges give one raw overhang per grounded island without
    // creating a floating tail or a warning-size cantilever.
    for index in 0..islands {
        let x = 32.0 + 6.0 * (index % 11) as f64;
        let y = 32.0 + 6.0 * (index / 11) as f64;
        let foot = [x - 1.0, y - 1.0, x + 1.0, y + 1.0];
        let ledge = [x - 2.0, y - 2.0, x + 2.0, y + 2.0];
        mesh.prism(&[(0.0, foot), (0.8, foot), (0.8, ledge), (3.0, ledge)]);
    }
    // A later isolated tail takes precedence over the later long cantilever
    // only if the early ledge layer did not disable tail detection.
    let tail = [103.0, 32.0, 106.0, 35.0];
    mesh.prism(&[(1.6, tail), (3.0, tail)]);
    let stem = [103.0, 41.0, 106.0, 44.0];
    let beam = [102.5, 40.5, 117.0, 44.5];
    mesh.prism(&[(0.0, stem), (2.0, stem), (2.0, beam), (3.0, beam)]);

    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/><Default Extension="png" ContentType="image/png"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#,
        ),
        ("3D/3dmodel.model", &mesh.model()),
    ] {
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(data.as_bytes()).unwrap();
    }
    let settings = "Metadata/project_settings.config";
    let mut template = ZipArchive::new(Cursor::new(TREE)).unwrap();
    archive
        .start_file(settings, SimpleFileOptions::default())
        .unwrap();
    io::copy(&mut template.by_name(settings).unwrap(), &mut archive).unwrap();
    archive.finish().unwrap().into_inner()
}

#[derive(Default)]
struct Mesh {
    vertices: Vec<[f64; 3]>,
    faces: Vec<[usize; 3]>,
}

impl Mesh {
    fn prism(&mut self, rings: &[(f64, [f64; 4])]) {
        let first = self.vertices.len();
        for &(z, [x0, y0, x1, y1]) in rings {
            self.vertices
                .extend([[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]]);
        }
        self.faces
            .extend([[first, first + 2, first + 1], [first, first + 3, first + 2]]);
        for pair in 0..rings.len() - 1 {
            let lower = first + pair * 4;
            for side in 0..4 {
                let a = lower + side;
                let b = lower + (side + 1) % 4;
                self.faces.extend([[a, b, b + 4], [a, b + 4, a + 4]]);
            }
        }
        let top = self.vertices.len() - 4;
        self.faces
            .extend([[top, top + 1, top + 2], [top, top + 2, top + 3]]);
    }

    fn model(&self) -> String {
        let mut xml = String::from(
            r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources><object id="1" type="model"><mesh><vertices>"#,
        );
        for [x, y, z] in &self.vertices {
            write!(xml, r#"<vertex x="{x}" y="{y}" z="{z}"/>"#).unwrap();
        }
        xml.push_str("</vertices><triangles>");
        for [a, b, c] in &self.faces {
            write!(xml, r#"<triangle v1="{a}" v2="{b}" v3="{c}"/>"#).unwrap();
        }
        xml.push_str(r#"</triangles></mesh></object></resources><build><item objectid="1"/></build></model>"#);
        xml
    }
}
