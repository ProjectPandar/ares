use std::io::Read;

use super::support::Runner;

const SAVED: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");

#[derive(Clone, Default)]
pub(super) struct Local {
    pub name: Option<Vec<u8>>,
    pub flags: Option<u16>,
    pub method: Option<u16>,
    pub crc: Option<u32>,
    pub comp: Option<u32>,
    pub uncomp: Option<u32>,
    pub extra: Option<Vec<u8>>,
}

#[derive(Clone)]
pub(super) struct E {
    pub name: Vec<u8>,
    pub flags: u16,
    pub method: u16,
    pub crc: u32,
    pub extra: Vec<u8>,
    pub comment: Vec<u8>,
    pub eattr: u32,
    pub vmade: u16,
    pub disk: u16,
    pub local: Local,
    pub payload: Vec<u8>,
    pub gap: Vec<u8>,
}

pub(super) fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

pub(super) fn base() -> Vec<E> {
    base_from(SAVED)
}

pub(super) fn base_from(input: &[u8]) -> Vec<E> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(input)).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut file = archive.by_index(index).unwrap();
            let mut payload = Vec::new();
            file.read_to_end(&mut payload).unwrap();
            E {
                name: file.name_raw().to_vec(),
                flags: 0x800,
                method: 0,
                crc: crc32(&payload),
                extra: Vec::new(),
                comment: Vec::new(),
                eattr: 0,
                vmade: 20,
                disk: 0,
                local: Local::default(),
                payload,
                gap: Vec::new(),
            }
        })
        .collect()
}

pub(super) fn entry(name: &str, payload: &[u8]) -> E {
    E {
        name: name.as_bytes().to_vec(),
        flags: 0x800,
        method: 0,
        crc: crc32(payload),
        extra: Vec::new(),
        comment: Vec::new(),
        eattr: 0,
        vmade: 20,
        disk: 0,
        local: Local::default(),
        payload: payload.to_vec(),
        gap: Vec::new(),
    }
}

pub(super) fn find<'a>(entries: &'a mut [E], name: &str) -> &'a mut E {
    entries
        .iter_mut()
        .find(|entry| entry.name == name.as_bytes())
        .unwrap()
}

pub(super) fn mutate(name: &str, change: impl FnOnce(&mut E)) -> Vec<E> {
    let mut entries = base();
    change(find(&mut entries, name));
    entries
}

pub(super) fn build(
    entries: &[E],
    trailing: &[u8],
    central_gap: &[u8],
    prefix: &[u8],
    delta: i32,
) -> Vec<u8> {
    let mut out = prefix.to_vec();
    let mut offsets = Vec::new();
    for entry in entries {
        offsets.push(out.len() as u32);
        let local = &entry.local;
        let name = local.name.as_deref().unwrap_or(&entry.name);
        let extra = local.extra.as_deref().unwrap_or(&entry.extra);
        let comp = local.comp.unwrap_or(entry.payload.len() as u32);
        let uncomp = local.uncomp.unwrap_or(entry.payload.len() as u32);
        out.extend_from_slice(b"PK\x03\x04");
        for value in [
            20u16,
            local.flags.unwrap_or(entry.flags),
            local.method.unwrap_or(entry.method),
            0,
            0,
        ] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&local.crc.unwrap_or(entry.crc).to_le_bytes());
        out.extend_from_slice(&comp.to_le_bytes());
        out.extend_from_slice(&uncomp.to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&(extra.len() as u16).to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(extra);
        out.extend_from_slice(&entry.payload);
        out.extend_from_slice(&entry.gap);
    }
    let cdir_ofs = out.len() as u32;
    let mut cdir = Vec::new();
    for (entry, offset) in entries.iter().zip(&offsets) {
        cdir.extend_from_slice(b"PK\x01\x02");
        cdir.extend_from_slice(&entry.vmade.to_le_bytes());
        cdir.extend_from_slice(&20u16.to_le_bytes());
        cdir.extend_from_slice(&entry.flags.to_le_bytes());
        cdir.extend_from_slice(&entry.method.to_le_bytes());
        cdir.extend_from_slice(&0u16.to_le_bytes());
        cdir.extend_from_slice(&0u16.to_le_bytes());
        cdir.extend_from_slice(&entry.crc.to_le_bytes());
        cdir.extend_from_slice(&(entry.payload.len() as u32).to_le_bytes());
        cdir.extend_from_slice(&(entry.payload.len() as u32).to_le_bytes());
        cdir.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
        cdir.extend_from_slice(&(entry.extra.len() as u16).to_le_bytes());
        cdir.extend_from_slice(&(entry.comment.len() as u16).to_le_bytes());
        cdir.extend_from_slice(&entry.disk.to_le_bytes());
        cdir.extend_from_slice(&0u16.to_le_bytes());
        cdir.extend_from_slice(&entry.eattr.to_le_bytes());
        cdir.extend_from_slice(&offset.to_le_bytes());
        cdir.extend_from_slice(&entry.name);
        cdir.extend_from_slice(&entry.extra);
        cdir.extend_from_slice(&entry.comment);
    }
    let cdir_size = cdir.len() as u32 + central_gap.len() as u32;
    out.extend_from_slice(&cdir);
    out.extend_from_slice(central_gap);
    let count = (entries.len() as i32 + delta) as u16;
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cdir_size.to_le_bytes());
    out.extend_from_slice(&cdir_ofs.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(trailing);
    out
}

pub(super) fn run_cases(runner: &Runner, cases: Vec<(String, Vec<u8>, [i32; 3])>) {
    let routes: [(&[&str], usize); 3] = [
        (&["--info"], 0),
        (&["--slice", "1", "--outputdir", "out"], 1),
        (&["--export-3mf", "out.3mf"], 2),
    ];
    for (label, input, expected) in &cases {
        for (args, index) in routes {
            let (native, _) = super::support::compare(
                runner,
                &format!("{label}-{index}"),
                ("saved.3mf", input),
                args,
                |_| {},
            );
            assert_eq!(native.code, Some(expected[index]), "{label}-{index}");
        }
    }
}

pub(super) fn bad_extract(entries: &mut [E], index: usize, kind: &str) {
    let item = &mut entries[index];
    match kind {
        "method" => {
            item.method = 99;
            item.local.method = Some(99);
        }
        "encrypted" => {
            item.flags |= 1;
            item.local.flags = Some(item.flags);
        }
        _ => item.crc ^= 1,
    }
}
