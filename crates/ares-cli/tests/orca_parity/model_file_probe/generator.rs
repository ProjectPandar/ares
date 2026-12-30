//! Generated STL/OLTP/OBJ/AMF/DRC inputs for the original `Model` probe:
//! sizes around the unit thresholds, zero volumes, constellations, multiple
//! volumes, mixed-case/non-ASCII names, and damaged files per format.

pub(super) struct Case {
    pub(super) name: String,
    pub(super) bytes: Vec<u8>,
}

pub(super) struct Rng(u64);

impl Rng {
    pub(super) fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }

    pub(super) fn range(&mut self, n: u64) -> u64 {
        (self.next() >> 32) % n
    }

    pub(super) fn f32(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * ((self.next() >> 40) as f32 / (1u32 << 24) as f32)
    }
}

const DRC_TINY: &[u8] = include_bytes!("../../../../../tests/parity/convert-unit-inputs/tiny.drc");

fn stl_binary([cx, cy, cz]: [f32; 3], [sx, sy, sz]: [f32; 3]) -> Vec<u8> {
    let mut out = vec![0u8; 80];
    let triangles: [[[f32; 3]; 3]; 12] = [
        [[0., 0., 0.], [1., 0., 0.], [1., 1., 0.]],
        [[0., 0., 0.], [1., 1., 0.], [0., 1., 0.]],
        [[0., 0., 1.], [1., 1., 1.], [1., 0., 1.]],
        [[0., 0., 1.], [0., 1., 1.], [1., 1., 1.]],
        [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.]],
        [[0., 0., 0.], [1., 0., 1.], [0., 0., 1.]],
        [[1., 0., 0.], [1., 1., 0.], [1., 1., 1.]],
        [[1., 0., 0.], [1., 1., 1.], [1., 0., 1.]],
        [[1., 1., 0.], [0., 1., 0.], [0., 1., 1.]],
        [[1., 1., 0.], [0., 1., 1.], [1., 1., 1.]],
        [[0., 1., 0.], [0., 0., 0.], [0., 0., 1.]],
        [[0., 1., 0.], [0., 0., 1.], [0., 1., 1.]],
    ];
    out.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
    for tri in triangles {
        out.extend_from_slice(&[0u8; 12]);
        for [x, y, z] in tri {
            out.extend_from_slice(&(cx + x * sx).to_le_bytes());
            out.extend_from_slice(&(cy + y * sy).to_le_bytes());
            out.extend_from_slice(&(cz + z * sz).to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

fn oltp_bytes(center: [f32; 3], size: [f32; 3]) -> Vec<u8> {
    let mut out = vec![0u8; 256];
    let stl = stl_binary(center, size);
    out.extend_from_slice(&stl[80..]);
    out
}

fn drc_scaled(scale: f32) -> Vec<u8> {
    let mut bytes = DRC_TINY.to_vec();
    let one = 1.0_f32.to_le_bytes();
    let scaled = scale.to_le_bytes();
    let mut i = 0;
    while i + 4 <= bytes.len() {
        if bytes[i..i + 4] == one {
            bytes[i..i + 4].copy_from_slice(&scaled);
        }
        i += 1;
    }
    bytes
}

fn obj_bytes(rng: &mut Rng, colored: bool, groups: usize, size: f32) -> Vec<u8> {
    let mut out = String::new();
    for group in 0..groups {
        if groups > 1 || rng.range(2) == 0 {
            out.push_str(&format!("o object_{group}\ng group_{group}\n"));
        }
        let base = group * 8;
        let vertices = [
            (0., 0., 0.),
            (size, 0., 0.),
            (size, size, 0.),
            (0., size, 0.),
            (0., 0., size),
            (size, 0., size),
            (size, size, size),
            (0., size, size),
        ];
        for (x, y, z) in vertices {
            if colored {
                out.push_str(&format!("v {x} {y} {z} 1 0 0\n"));
            } else {
                out.push_str(&format!("v {x} {y} {z}\n"));
            }
        }
        for tri in [
            [1, 3, 2],
            [1, 4, 3],
            [5, 6, 7],
            [5, 7, 8],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 4, 8],
            [3, 8, 7],
            [4, 1, 5],
            [4, 5, 8],
        ] {
            out.push_str(&format!(
                "f {} {} {}\n",
                tri[0] + base,
                tri[1] + base,
                tri[2] + base
            ));
        }
    }
    out.into_bytes()
}

#[path = "generator/amf.rs"]
mod amf;
use amf::{AmfInstance, AmfVolume, amf_xml, box_volume, random_amf};

pub(super) fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    let mut add = |name: &str, bytes: Vec<u8>| {
        cases.push(Case {
            name: name.to_owned(),
            bytes,
        })
    };
    // Directed size, zero-volume, constellation, multi-volume, naming and damaged rows.
    type Maker = (&'static str, fn(f32) -> Vec<u8>);
    let makers: [Maker; 2] = [
        ("stl", |s| stl_binary([0.0; 3], [s; 3])),
        ("oltp", |s| oltp_bytes([0.0; 3], [s; 3])),
    ];
    for (ext, make) in makers {
        for (label, size) in [
            ("tiny", 0.1_f32),
            ("inches", 0.5_f32),
            ("one", 1.0_f32),
            ("near8", 2.0_f32),
            ("large", 3.0_f32),
            ("zero", 0.0_f32),
        ] {
            add(&format!("{label}.{ext}"), make(size));
        }
        add(&format!("PART.{ext}"), make(1.0));
        add(&format!("模型.{ext}"), make(1.0));
        add(&format!("my.part.{ext}"), make(1.0));
        add(&format!("bad.{ext}"), b"not a model".to_vec());
        add(&format!("truncated.{ext}"), make(1.0)[..40].to_vec());
        add(&format!("empty.{ext}"), Vec::new());
    }
    for (label, scale) in [
        ("drc-tiny", 0.1_f32),
        ("drc-inches", 0.5_f32),
        ("drc-one", 1.0_f32),
        ("drc-large", 3.0_f32),
        ("drc-zero", 0.0_f32),
    ] {
        add(&format!("{label}.drc"), drc_scaled(scale));
    }
    add("drc-bad.drc", b"not draco".to_vec());
    add("drc-truncated.drc", drc_scaled(1.0)[..20].to_vec());
    add("drc-empty.drc", Vec::new());
    add("PART.DRC", drc_scaled(1.0));
    add("模型.drc", drc_scaled(1.0));
    add("my.drc.drc", drc_scaled(1.0));

    let mut rng = Rng(0x625a_2026_1229);
    for (label, size, groups, colored) in [
        ("obj-tiny", 0.1_f32, 1, false),
        ("obj-inches", 0.5_f32, 1, false),
        ("obj-one", 1.0_f32, 1, false),
        ("obj-near8", 2.0_f32, 1, false),
        ("obj-large", 3.0_f32, 1, false),
        ("obj-zero", 0.0_f32, 1, false),
        ("obj-groups", 1.0_f32, 3, false),
        ("obj-groups-colored", 0.5_f32, 2, true),
    ] {
        add(
            &format!("{label}.obj"),
            obj_bytes(&mut rng, colored, groups, size),
        );
    }
    add("模型.Obj", obj_bytes(&mut rng, false, 1, 1.0));
    add("PART.OBJ", obj_bytes(&mut rng, false, 1, 1.0));
    add("my.part.obj", obj_bytes(&mut rng, false, 2, 1.0));
    add("bad.obj", b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 9\n".to_vec());
    add(
        "bad-face.obj",
        b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2\n".to_vec(),
    );
    add(
        "bad-poly.obj",
        b"v 0 0 0\nv 1 0 0\nv 0 1 0\nv 1 1 0\nv 2 2 0\nf 1 2 3 4 5\n".to_vec(),
    );
    add("empty.obj", Vec::new());

    let flat = |pos| AmfVolume {
        pos,
        size: [1.0, 1.0, 0.0],
    };
    for (label, volume) in [
        ("amf-tiny", box_volume([0.0; 3], 0.1)),
        ("amf-inches", box_volume([0.0; 3], 0.5)),
        ("amf-one", box_volume([0.0; 3], 1.0)),
        ("amf-near8", box_volume([0.0; 3], 2.0)),
        ("amf-large", box_volume([0.0; 3], 3.0)),
        ("amf-zero", flat([0.0; 3])),
    ] {
        add(
            label.to_owned().as_str(),
            amf_xml("millimeter", &[("part", vec![volume])], &[]),
        );
    }
    add(
        "amf-multi-volume.amf",
        amf_xml(
            "millimeter",
            &[(
                "part",
                vec![box_volume([0.0; 3], 1.0), box_volume([3.0, 0.0, 0.0], 1.0)],
            )],
            &[],
        ),
    );
    add(
        "amf-all-zero.amf",
        amf_xml(
            "millimeter",
            &[
                ("a", vec![flat([0.0; 3])]),
                ("b", vec![flat([2.0, 0.0, 0.0])]),
            ],
            &[],
        ),
    );
    add(
        "amf-unplaced-first.amf",
        amf_xml(
            "millimeter",
            &[
                ("first", vec![box_volume([0.0; 3], 1.0)]),
                ("second", vec![box_volume([0.0; 3], 1.0)]),
            ],
            &[AmfInstance {
                object: 1,
                delta: [0.0, 0.0, 10.0],
                rotation: [0.0; 3],
                scale: [1.0; 3],
                printable: true,
            }],
        ),
    );
    add(
        "amf-unplaced-second.amf",
        amf_xml(
            "millimeter",
            &[
                ("first", vec![box_volume([0.0; 3], 1.0)]),
                ("second", vec![box_volume([0.0; 3], 1.0)]),
            ],
            &[AmfInstance {
                object: 0,
                delta: [0.0, 0.0, 10.0],
                rotation: [0.0; 3],
                scale: [1.0; 3],
                printable: true,
            }],
        ),
    );
    add(
        "amf-constellation-merge.amf",
        amf_xml(
            "millimeter",
            &[("part", vec![box_volume([0.0; 3], 1.0)])],
            &[
                AmfInstance {
                    object: 0,
                    delta: [0.0, 0.0, 0.0],
                    rotation: [0.0; 3],
                    scale: [1.0; 3],
                    printable: true,
                },
                AmfInstance {
                    object: 0,
                    delta: [5.0, 0.0, 30.0],
                    rotation: [0.0, 0.0, 45.0],
                    scale: [1.0; 3],
                    printable: true,
                },
            ],
        ),
    );
    add(
        "amf-constellation-printable.amf",
        amf_xml(
            "millimeter",
            &[("part", vec![box_volume([0.0; 3], 1.0)])],
            &[
                AmfInstance {
                    object: 0,
                    delta: [0.0, 0.0, 0.0],
                    rotation: [0.0; 3],
                    scale: [1.0; 3],
                    printable: true,
                },
                AmfInstance {
                    object: 0,
                    delta: [10.0, 0.0, 0.0],
                    rotation: [10.0, 20.0, 30.0],
                    scale: [1.5, 0.5, 2.0],
                    printable: false,
                },
            ],
        ),
    );
    add(
        "模型.amf",
        amf_xml(
            "millimeter",
            &[("part", vec![box_volume([0.0; 3], 1.0)])],
            &[],
        ),
    );
    add(
        "my.part.Obj.amf",
        amf_xml("inch", &[("part", vec![box_volume([0.0; 3], 1.0)])], &[]),
    );
    add("bad.amf", b"<amf>".to_vec());
    add("empty.amf", Vec::new());
    add(
        "bad-mesh.amf",
        b"<amf unit=\"millimeter\"><object id=\"1\"><mesh></mesh></object></amf>".to_vec(),
    );

    let formats = ["stl", "oltp", "obj", "amf", "drc"];
    for index in 0..320 {
        let format = formats[index % formats.len()];
        let name = match format {
            "stl" => format!("part{index}.stl"),
            "oltp" => format!("part{index}.oltp"),
            "obj" => format!("part{index}.obj"),
            "amf" => format!("part{index}.amf"),
            _ => format!("part{index}.drc"),
        };
        let bytes = match format {
            "stl" => stl_binary(
                [rng.f32(0., 100.), rng.f32(0., 100.), rng.f32(0., 50.)],
                [rng.f32(0.1, 3.0), rng.f32(0.1, 3.0), rng.f32(0.1, 3.0)],
            ),
            "oltp" => oltp_bytes(
                [rng.f32(0., 100.), rng.f32(0., 100.), rng.f32(0., 50.)],
                [rng.f32(0.1, 3.0), rng.f32(0.1, 3.0), rng.f32(0.1, 3.0)],
            ),
            "obj" => {
                let colored = rng.range(3) == 0;
                let groups = 1 + rng.range(3) as usize;
                let size = [0.1, 0.5, 1.0, 2.0, 3.0][rng.range(5) as usize];
                obj_bytes(&mut rng, colored, groups, size)
            }
            "amf" => random_amf(&mut rng),
            _ => drc_scaled([0.1, 0.5, 1.0, 3.0, 0.0][rng.range(5) as usize]),
        };
        add(&name, bytes);
    }
    cases
}

pub(super) fn probe_rng() -> Rng {
    Rng(0x625a_2026_1228)
}
