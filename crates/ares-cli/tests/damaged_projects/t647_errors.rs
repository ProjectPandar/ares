use super::t647_zip::{E, bad_extract, base, build, entry};

type Case = (String, Vec<u8>, [i32; 3]);

fn push(
    cases: &mut Vec<Case>,
    label: &str,
    entries: &[E],
    trailing: &[u8],
    gap: &[u8],
    prefix: &[u8],
    delta: i32,
    expected: [i32; 3],
) {
    cases.push((
        label.to_owned(),
        build(entries, trailing, gap, prefix, delta),
        expected,
    ));
}

pub(super) fn error_cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for kind in ["method", "encrypted", "crc"] {
        let after = |target: &str| {
            let mut entries = base();
            let index = entries
                .iter()
                .position(|entry| entry.name == target.as_bytes())
                .unwrap();
            bad_extract(&mut entries, index, kind);
            entries
        };
        push(
            &mut cases,
            &format!("{kind}-unread-sliceinfo"),
            &after("Metadata/slice_info.config"),
            &[],
            &[],
            &[],
            0,
            [0, 0, 0],
        );
        let mut unknown = base();
        let mut extra = entry("Extra/unread.txt", b"hello");
        match kind {
            "method" => {
                extra.method = 99;
                extra.local.method = Some(99);
            }
            "encrypted" => {
                extra.flags |= 1;
                extra.local.flags = Some(extra.flags);
            }
            _ => extra.crc ^= 1,
        }
        unknown.push(extra);
        push(
            &mut cases,
            &format!("{kind}-unknown-unread"),
            &unknown,
            &[],
            &[],
            &[],
            0,
            [0, 0, 0],
        );
        push(
            &mut cases,
            &format!("{kind}-project-settings"),
            &after("Metadata/project_settings.config"),
            &[],
            &[],
            &[],
            0,
            [0, 205, 0],
        );
        push(
            &mut cases,
            &format!("{kind}-model-settings"),
            &after("Metadata/model_settings.config"),
            &[],
            &[],
            &[],
            0,
            [250, 250, 250],
        );
        push(
            &mut cases,
            &format!("{kind}-root-model"),
            &after("3D/3dmodel.model"),
            &[],
            &[],
            &[],
            0,
            [250, 250, 250],
        );
        push(
            &mut cases,
            &format!("{kind}-root-rels"),
            &after("_rels/.rels"),
            &[],
            &[],
            &[],
            0,
            [250, 250, 250],
        );
        push(
            &mut cases,
            &format!("{kind}-subrels"),
            &after("3D/_rels/3dmodel.model.rels"),
            &[],
            &[],
            &[],
            0,
            [0, 250, 0],
        );
        let mut optional = base();
        optional.extend([
            entry(
                "Metadata/layer_heights_profile.txt",
                b"object_id=2|0;0.2;0.2;0.2;0.2\n",
            ),
            entry(
                "Metadata/layer_config_ranges.xml",
                b"<objects><object id=\"2\"><range min_z=\"0\" max_z=\"10\"/></object></objects>",
            ),
            entry(
                "Metadata/brim_ear_points.txt",
                b"brim_points_format_version=0\n",
            ),
            entry("Metadata/cut_information.xml", b"<objects/>"),
            entry(
                "Metadata/custom_gcode_per_layer.xml",
                b"<custom_gcodes_per_layer/>",
            ),
            entry(
                "Metadata/process_settings_1.json",
                b"{\"version\":\"2.5.0.0\",\"name\":\"P\"}",
            ),
        ]);
        for item in &mut optional[base().len()..] {
            bad_extract(std::slice::from_mut(item), 0, kind);
        }
        push(
            &mut cases,
            &format!("{kind}-optional-sidecars"),
            &optional,
            &[],
            &[],
            &[],
            0,
            [0, 0, 0],
        );
    }
    cases
}
