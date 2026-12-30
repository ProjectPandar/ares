use super::Rng;

pub(super) struct AmfVolume {
    pub(super) pos: [f32; 3],
    pub(super) size: [f32; 3],
}

pub(super) struct AmfInstance {
    pub(super) object: usize,
    pub(super) delta: [f32; 3],
    pub(super) rotation: [f32; 3],
    pub(super) scale: [f32; 3],
    pub(super) printable: bool,
}

pub(super) fn amf_xml(
    unit: &str,
    objects: &[(&str, Vec<AmfVolume>)],
    instances: &[AmfInstance],
) -> Vec<u8> {
    let mut xml = format!("<?xml version=\"1.0\"?><amf unit=\"{unit}\">");
    for (index, (name, volumes)) in objects.iter().enumerate() {
        xml.push_str(&format!(
            "<object id=\"{}\"><metadata type=\"name\">{}</metadata><mesh><vertices>",
            index + 1,
            name
        ));
        let mut vertices = Vec::new();
        for volume in volumes {
            let [sx, sy, sz] = volume.size;
            let offsets = [
                (0., 0., 0.),
                (sx, 0., 0.),
                (sx, sy, 0.),
                (0., sy, 0.),
                (0., 0., sz),
                (sx, 0., sz),
                (sx, sy, sz),
                (0., sy, sz),
            ];
            for (dx, dy, dz) in offsets {
                vertices.push((volume.pos[0] + dx, volume.pos[1] + dy, volume.pos[2] + dz));
            }
        }
        for (x, y, z) in &vertices {
            xml.push_str(&format!(
                "<vertex><coordinates><x>{x}</x><y>{y}</y><z>{z}</z></coordinates></vertex>"
            ));
        }
        xml.push_str("</vertices>");
        for (volume_index, _) in volumes.iter().enumerate() {
            let base = volume_index * 8;
            xml.push_str("<volume>");
            for tri in [
                [0, 2, 1],
                [0, 3, 2],
                [4, 5, 6],
                [4, 6, 7],
                [0, 1, 5],
                [0, 5, 4],
                [1, 2, 6],
                [1, 6, 5],
                [2, 3, 7],
                [2, 7, 6],
                [3, 0, 4],
                [3, 4, 7],
            ] {
                xml.push_str(&format!(
                    "<triangle><v1>{}</v1><v2>{}</v2><v3>{}</v3></triangle>",
                    base + tri[0],
                    base + tri[1],
                    base + tri[2]
                ));
            }
            xml.push_str("</volume>");
        }
        xml.push_str("</mesh></object>");
    }
    if !instances.is_empty() {
        xml.push_str("<constellation id=\"1\">");
        for instance in instances {
            xml.push_str(&format!(
                "<instance objectid=\"{}\"><deltax>{}</deltax><deltay>{}</deltay><deltaz>{}</deltaz><rx>{}</rx><ry>{}</ry><rz>{}</rz><scalex>{}</scalex><scaley>{}</scaley><scalez>{}</scalez>",
                instance.object + 1,
                instance.delta[0],
                instance.delta[1],
                instance.delta[2],
                instance.rotation[0],
                instance.rotation[1],
                instance.rotation[2],
                instance.scale[0],
                instance.scale[1],
                instance.scale[2]
            ));
            if !instance.printable {
                xml.push_str("<printable>0</printable>");
            }
            xml.push_str("</instance>");
        }
        xml.push_str("</constellation>");
    }
    xml.push_str("</amf>");
    xml.into_bytes()
}

pub(super) fn box_volume(pos: [f32; 3], size: f32) -> AmfVolume {
    AmfVolume {
        pos,
        size: [size, size, size],
    }
}

pub(super) fn random_amf(rng: &mut Rng) -> Vec<u8> {
    let unit = if rng.range(4) == 0 {
        "inch"
    } else {
        "millimeter"
    };
    let objects = 1 + rng.range(3) as usize;
    let mut specs = Vec::new();
    for index in 0..objects {
        let tiny = rng.range(5) == 0;
        let size = if tiny { 0.1 } else { rng.f32(0.5, 3.0) };
        let zero = rng.range(7) == 0;
        let count = 1 + rng.range(3) as usize;
        let mut volumes = Vec::new();
        for volume in 0..count {
            let z = if rng.range(5) == 0 {
                0.0
            } else {
                rng.f32(0.0, 40.0)
            };
            let mut item = box_volume(
                [volume as f32 * size, 0.0, z],
                if zero { 0.0 } else { size },
            );
            if rng.range(5) == 0 {
                item.size = [size, size, size * 0.5];
            }
            volumes.push(item);
        }
        let name = if rng.range(4) == 0 {
            String::new()
        } else if rng.range(5) == 0 {
            format!("名称{index}")
        } else if rng.range(5) == 0 {
            format!("PART{index}")
        } else {
            format!("part{index}")
        };
        specs.push((name, volumes));
    }
    let mut instances = Vec::new();
    if rng.range(2) == 0 {
        let count = 1 + rng.range(3) as usize;
        for position in 0..count {
            let object = rng.range(objects as u64) as usize;
            let rotation = if rng.range(3) == 0 {
                [rng.f32(0.0, 90.0), rng.f32(0.0, 90.0), rng.f32(0.0, 180.0)]
            } else {
                [0.0, 0.0, 0.0]
            };
            let scale = if rng.range(3) == 0 {
                [rng.f32(0.5, 2.0), rng.f32(0.5, 2.0), rng.f32(0.5, 2.0)]
            } else {
                [1.0, 1.0, 1.0]
            };
            instances.push(AmfInstance {
                object,
                delta: [
                    if position == 0 {
                        0.0
                    } else {
                        rng.f32(0.0, 20.0)
                    },
                    0.0,
                    if rng.range(2) == 0 {
                        0.0
                    } else {
                        rng.f32(1.0, 40.0)
                    },
                ],
                rotation,
                scale,
                printable: rng.range(4) != 0,
            });
        }
    }
    amf_xml(
        unit,
        &specs
            .iter()
            .map(|(name, volumes)| {
                (
                    name.as_str(),
                    volumes
                        .iter()
                        .map(|v| AmfVolume {
                            pos: v.pos,
                            size: v.size,
                        })
                        .collect(),
                )
            })
            .collect::<Vec<_>>(),
        &instances,
    )
}
