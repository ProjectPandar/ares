use super::t647_zip::{E, base, build, crc32, entry, find, mutate};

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

pub(super) fn archive_cases() -> Vec<Case> {
    let mut cases = Vec::new();
    push(&mut cases, "baseline", &base(), &[], &[], &[], 0, [0, 0, 0]);
    let mut active = base();
    let mut attrs = entry("Metadata/", &[]);
    attrs.vmade = (3 << 8) | 20;
    attrs.eattr = 0o40755 << 16;
    active.insert(0, attrs);
    active.push(entry("3D/", &[]));
    active.push(entry("Extra/", &[]));
    let mut aux = entry("Auxiliaries/", &[]);
    aux.eattr = 0x10;
    active.push(aux);
    push(
        &mut cases,
        "directories",
        &active,
        &[],
        &[],
        &[],
        0,
        [0, 0, 0],
    );
    let names = [
        "Auxiliaries/Model Pictures/part #1.png",
        "Auxiliaries/Model Pictures/50% infill.png",
        "Auxiliaries/Model Pictures/what?.png",
        "100%.txt",
        "Metadata/a%zz.txt",
        "Metadata/%2F.txt",
        "c:/x.txt",
        "http://a/b.txt",
        "./dot.txt",
        "../out.txt",
        "Metadata/../up.txt",
        "Metadata//double.txt",
        "a\\b.txt",
    ];
    let mut ordinary = base();
    ordinary.extend(names.into_iter().map(|name| entry(name, b"x")));
    push(
        &mut cases,
        "ordinary-names",
        &ordinary,
        &[],
        &[],
        &[],
        0,
        [0, 0, 0],
    );
    push(
        &mut cases,
        "trailing-64",
        &base(),
        &vec![0; 64],
        &[],
        &[],
        0,
        [0, 0, 0],
    );
    push(
        &mut cases,
        "trailing-60000",
        &base(),
        &vec![b'X'; 60000],
        &[],
        &[],
        0,
        [0, 0, 0],
    );
    push(
        &mut cases,
        "trailing-70000",
        &base(),
        &vec![b'X'; 70000],
        &[],
        &[],
        0,
        [250, 250, 250],
    );
    let mut leading = base();
    for item in &mut leading {
        item.name.insert(0, b'/');
    }
    push(
        &mut cases,
        "leading-slash-all",
        &leading,
        &[],
        &[],
        &[],
        0,
        [250, 250, 250],
    );
    let mut dup_settings = base();
    let mut copy = find(&mut dup_settings, "Metadata/model_settings.config").clone();
    copy.name = b"METADATA/MODEL_SETTINGS.CONFIG".to_vec();
    dup_settings.push(copy);
    push(
        &mut cases,
        "dup-model-settings-case",
        &dup_settings,
        &[],
        &[],
        &[],
        0,
        [250, 250, 250],
    );
    let mut dup_custom = base();
    dup_custom.push(entry(
        "Metadata/custom_gcode_per_layer.xml",
        b"<custom_gcodes_per_layer><plate><plate_info id=\"1\"/></plate></custom_gcodes_per_layer>",
    ));
    let mut copy = dup_custom.last().unwrap().clone();
    copy.name = b"METADATA/CUSTOM_GCODE_PER_LAYER.XML".to_vec();
    dup_custom.push(copy);
    push(
        &mut cases,
        "dup-custom-gcode-case",
        &dup_custom,
        &[],
        &[],
        &[],
        0,
        [0, 0, 0],
    );
    let mut dup_ranges = base();
    dup_ranges.push(entry(
        "Metadata/layer_config_ranges.xml",
        b"<objects><object id=\"2\"><range min_z=\"0\" max_z=\"10\"/></object></objects>",
    ));
    let mut copy = dup_ranges.last().unwrap().clone();
    copy.name = b"METADATA/LAYER_CONFIG_RANGES.XML".to_vec();
    dup_ranges.push(copy);
    push(
        &mut cases,
        "dup-layer-ranges-case",
        &dup_ranges,
        &[],
        &[],
        &[],
        0,
        [0, 0, 0],
    );
    let mut dup_extra = base();
    dup_extra.push(entry("Extra/dup.txt", b"a"));
    dup_extra.push(entry("Extra/dup.txt", b"b"));
    push(
        &mut cases,
        "dup-exact-unknown",
        &dup_extra,
        &[],
        &[],
        &[],
        0,
        [0, 0, 0],
    );
    let mut dup_root = base();
    let mut copy = find(&mut dup_root, "3D/3dmodel.model").clone();
    copy.name = b"3d/3DMODEL.MODEL".to_vec();
    copy.payload = String::from_utf8(copy.payload)
        .unwrap()
        .replacen(
            "<metadata name=\"Title\"></metadata>",
            "<metadata name=\"Title\">SECOND</metadata>",
            1,
        )
        .into_bytes();
    copy.crc = crc32(&copy.payload);
    dup_root.push(copy);
    push(
        &mut cases,
        "dup-root-model-case",
        &dup_root,
        &[],
        &[],
        &[],
        0,
        [0, 0, 0],
    );
    let mut dup_settings_raw = base();
    let copy = find(&mut dup_settings_raw, "Metadata/model_settings.config").clone();
    dup_settings_raw.push(copy);
    push(
        &mut cases,
        "dup-exact-model-settings",
        &dup_settings_raw,
        &[],
        &[],
        &[],
        0,
        [250, 250, 250],
    );
    push(
        &mut cases,
        "config-backslash",
        &mutate("Metadata/project_settings.config", |e| {
            e.name = b"Metadata\\project_settings.config".to_vec();
        }),
        &[],
        &[],
        &[],
        0,
        [0, 0, 0],
    );
    let mut all_back = base();
    for item in &mut all_back {
        item.name = item
            .name
            .iter()
            .map(|&b| if b == b'/' { b'\\' } else { b })
            .collect();
    }
    push(
        &mut cases,
        "all-backslash",
        &all_back,
        &[],
        &[],
        &[],
        0,
        [250, 250, 250],
    );
    let local = mutate("Metadata/project_settings.config", |e| {
        e.local.name = Some(b"Metadata/DIFFERENT.config".to_vec());
        e.local.method = Some(99);
        e.local.flags = Some(1);
        e.local.crc = Some(e.crc ^ 1);
        e.local.comp = Some(e.payload.len() as u32 + 1);
    });
    push(
        &mut cases,
        "local-header-differs",
        &local,
        &[],
        &[],
        &[],
        0,
        [0, 0, 0],
    );
    push(
        &mut cases,
        "count-plus-one",
        &base(),
        &[],
        &[],
        &[],
        1,
        [250, 250, 250],
    );
    push(
        &mut cases,
        "count-minus-one",
        &base(),
        &[],
        &[],
        &[],
        -1,
        [250, 250, 250],
    );
    let mut garbage = base();
    garbage[1].gap = b"GARBAGE".to_vec();
    push(
        &mut cases,
        "garbage-between",
        &garbage,
        &[],
        &[],
        &[],
        0,
        [0, 0, 0],
    );
    push(
        &mut cases,
        "garbage-central",
        &base(),
        &[],
        b"GARBAGE",
        &[],
        0,
        [0, 0, 0],
    );
    push(
        &mut cases,
        "prefix-text",
        &base(),
        &[],
        &[],
        b"not a zip preamble\n",
        0,
        [0, 0, 0],
    );
    cases
}
